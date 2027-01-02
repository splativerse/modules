//! A single inherited erosion episode. Rock is an estimate from the local
//! crust. The live weather event never changes this ledger or its terrain.
use super::*;

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stock {
    pub coarse_kg: f64,
    pub fines_kg: f64,
    pub basalt_kg: f64,
    pub travel_kg_m: f64,
}

impl Stock {
    pub fn kg(self) -> f64 {
        self.coarse_kg + self.fines_kg
    }
    fn fragment(&mut self, fraction: f64) {
        let broken = self.coarse_kg * sat(fraction);
        self.coarse_kg -= broken;
        self.fines_kg += broken;
    }
    fn add(&mut self, b: Stock) {
        self.coarse_kg += b.coarse_kg;
        self.fines_kg += b.fines_kg;
        self.basalt_kg += b.basalt_kg;
        self.travel_kg_m += b.travel_kg_m;
    }
    fn retain(&mut self, coarse: f64, fines: f64) -> Stock {
        let mut out = Stock {
            coarse_kg: self.coarse_kg * sat(coarse),
            fines_kg: self.fines_kg * sat(fines),
            ..Stock::default()
        };
        // Sorting selects size. Within each size class the parent mixture
        // and travel distance use the well-mixed approximation.
        let fraction = if self.kg() > 0. {
            out.kg() / self.kg()
        } else {
            0.
        };
        out.basalt_kg = self.basalt_kg * fraction;
        out.travel_kg_m = self.travel_kg_m * fraction;
        self.coarse_kg -= out.coarse_kg;
        self.fines_kg -= out.fines_kg;
        self.basalt_kg -= out.basalt_kg;
        self.travel_kg_m -= out.travel_kg_m;
        out
    }
}

#[derive(Clone, Copy, Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deposit {
    pub cell: u32,
    pub interval: usize,
    pub source: Stock,
    pub incoming: Stock,
    pub toe: Stock,
    pub bar: Stock,
    pub outgoing: Stock,
    pub grade: f64,
}

#[derive(Clone, Copy, Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    pub released: Stock,
    pub apron: Stock,
    pub bed: Stock,
    pub exported: Stock,
    pub residual_kg: f64,
}

impl Deposit {
    fn route(&mut self, length: f64, fall: f64, impacts: u32, stream: bool) {
        let mut load = self.source;
        // Short gravity transport and in-place fragmentation precede
        // entrainment. No contemporary discharge is implied by either.
        load.travel_kg_m = load.kg() * fall;
        load.fragment(1. - (-0.046 * impacts as f64).exp());
        self.toe = if stream {
            load.retain(0.68, 0.24)
        } else {
            load.retain(1., 1.)
        };
        load.add(self.incoming);
        let km = length * 0.001;
        load.travel_kg_m += load.kg() * length;
        load.fragment(1. - (-km / 24.).exp());
        // Shorter settling length for gravel. Flatter reaches retain more
        // of both fractions. Half an interval for distributed supply.
        let mobility = 1. + self.grade * 180.;
        self.bar = load.retain(
            1. - (-km / (1.8 * mobility)).exp(),
            1. - (-km / (24. * mobility)).exp(),
        );
        self.outgoing = load;
    }
}

pub(super) fn history(
    t: &Terrain,
    strips: &[BedStrip],
    segments: &mut [Segment],
) -> Result<Budget, Invalid> {
    let mut budget = Budget::default();
    if !strips.iter().any(|s| s.graded) {
        return Ok(budget);
    }
    if strips.iter().any(|s| !s.graded) {
        return Err(Invalid("mixed bank models"));
    }
    let mut tail = strips
        .iter()
        .find(|h| !strips.iter().any(|s| s.to == h.from))
        .ok_or(Invalid("missing course head"))?
        .from;
    let mut load = Stock::default();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(strip) = strips.iter().find(|s| s.from == tail) {
        if !seen.insert(tail) {
            return Err(Invalid("cyclic main stem"));
        }
        let offset: usize = strips
            .iter()
            .take_while(|s| s.from != tail)
            .map(|s| s.knots.len() - 1)
            .sum();
        for (i, s) in segments[offset..offset + strip.knots.len() - 1]
            .iter_mut()
            .enumerate()
        {
            let p = (s.a + s.axis * 0.5).normalize();
            let o = t.observe(p.to_array(), 0.)?;
            if o.height_m <= 0. {
                continue;
            }
            let length = s.axis.length();
            let fall = (o.height_m - (s.start + s.end) * 0.5).clamp(0., 100.);
            // Representative 8 mm spall over two scarp faces, bulk
            // density 2650 kg/m³. This traces mobile supply only.
            let rock = o.landforms.estimated_basalt();
            let mass = 2. * length * fall * 0.008 * 2650. * (1. - 0.85 * o.landforms.sediment);
            let source = Stock {
                coarse_kg: mass,
                basalt_kg: mass * rock,
                ..Stock::default()
            };
            let mut d = Deposit {
                cell: tail,
                interval: i,
                source,
                incoming: load,
                grade: ((s.start - s.end) / length).max(0.),
                ..Deposit::default()
            };
            d.route(length, fall, (fall / 2.).round() as u32, true);
            load = d.outgoing;
            budget.released.add(source);
            budget.apron.add(d.toe);
            budget.bed.add(d.bar);
            s.deposit = Some(d);
        }
        tail = strip.to;
    }
    if seen.len() != strips.len() {
        return Err(Invalid("disconnected main stem"));
    }
    budget.exported = load;
    budget.residual_kg = budget.released.kg() - budget.apron.kg() - budget.bed.kg() - load.kg();
    if budget.residual_kg.abs() > 1e-10 * budget.released.kg().max(1.) {
        return Err(Invalid("unbalanced sediment"));
    }
    Ok(budget)
}

#[test]
fn inherited_scree_and_stream_transport() {
    let run = |impacts, stream| {
        let mut d = Deposit {
            source: Stock {
                coarse_kg: 10_000.,
                basalt_kg: 2500.,
                ..Stock::default()
            },
            ..Deposit::default()
        };
        d.route(500., 16., impacts, stream);
        assert!((d.source.kg() - d.toe.kg() - d.bar.kg() - d.outgoing.kg()).abs() < 1e-9);
        assert!(
            (d.source.basalt_kg - d.toe.basalt_kg - d.bar.basalt_kg - d.outgoing.basalt_kg).abs()
                < 1e-9
        );
        d
    };
    let dry = run(0, false);
    let broken = run(8, false);
    assert_eq!(dry.toe.kg(), broken.toe.kg());
    assert_eq!(dry.toe.fines_kg, 0.);
    assert!(broken.toe.fines_kg > 0.);
    assert_eq!(broken.outgoing.kg(), 0.);
    let wet = run(8, true);
    assert!(wet.outgoing.kg() > 0. && wet.bar.kg() > 0.);
    assert!(wet.bar.coarse_kg / wet.bar.kg() > wet.outgoing.coarse_kg / wet.outgoing.kg());
}
