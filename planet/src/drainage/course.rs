//! One regional main stem per coastal outlet. Select using the unchanging
//! parent watershed. Storms fill the resulting bed, never choose its shape.
use super::*;
use std::collections::BTreeMap;

pub struct Course {
    pub banks: Banks,
    pub flow: RunoffMap,
    pub links: Vec<u32>,
    pub coverage: Vec<Support>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Support {
    pub cell: u32,
    pub intervals: usize,
    pub min_bank_m: f64,
    pub min_depth_m: f64,
    pub max_spacing_m: f64,
    pub sea_contact: bool,
    /// Maximum stage at an opening onto the sea, separate from bank clearance.
    pub opening_stage_m: f64,
    pub unresolved: Vec<usize>,
}

impl SurfaceRoutes {
    fn main_stem(&self, outlet: usize) -> Vec<usize> {
        if self.height[outlet] > 0. {
            return vec![];
        }
        let mut tail = outlet;
        let mut path = vec![];
        // Largest open donor, ties in cell order. Keep bounded coverage
        // explicit, including where tributaries enter from upstream.
        for _ in 0..6 {
            let mut best = None;
            for (i, &to) in self.receiver.iter().enumerate() {
                if to != tail as i32
                    || self.spill[i] > self.height[i]
                    || self.height[i] <= self.height[tail]
                {
                    continue;
                }
                if best.is_none_or(|k| self.area[i] > self.area[k]) {
                    best = Some(i);
                }
            }
            let Some(i) = best else { break };
            path.push(i);
            tail = i;
        }
        path.reverse();
        path
    }
}

impl Terrain {
    /// Return the main stem for the outlet draining this point. Hydrology
    /// includes all regional contributors even beyond the detailed course.
    pub fn course(
        &self,
        up: [f64; 3],
        weather: &conditions::Conditions,
    ) -> Result<Option<Course>, Invalid> {
        let network = self.surface_network()?;
        let outlet = network.outlet[cell(up)?] as usize;
        let path = network.main_stem(outlet);
        if path.is_empty() {
            return Ok(None);
        }
        let mut channels = Vec::new();
        let mut strips: Vec<BedStrip> = Vec::new();
        let mut widths = BTreeMap::new();
        let mut previous = f64::INFINITY;
        let radius = self.recipe.radius_km * 1000.;
        for &id in &path {
            // Model estimate, not measured lithology or a flow boundary.
            // Effective bankfull width proportional to sqrt(drainage area).
            let width = (0.22 * (network.area[id] / 1e6).sqrt()).clamp(3., 60.);
            widths.insert(id as u32, width);
            let mut c = self
                .channel(center(id).to_array(), None)?
                .ok_or(Invalid("missing regional receiver"))?;
            // Keep within the signed survey and current interval budgets.
            let n = c.directions.len() - 1;
            let steps = n.min(960 / path.len());
            let mut points: Vec<_> = (0..=steps)
                .map(|k| V::from_array(c.directions[(k * n + steps / 2) / steps]))
                .collect();
            // Stop the fresh-water budget at the actual coast. An inland
            // crossing followed by re-emergence needs separate resolution.
            let mut exit = None;
            for (i, &p) in points.iter().enumerate() {
                if self.ground(p.to_array())? <= 0. {
                    exit.get_or_insert(i);
                } else if exit.is_some() {
                    return Ok(None);
                }
            }
            if let Some(i) = exit {
                if i == 0 || c.to as usize != outlet {
                    return Ok(None);
                }
                let mut a = points[i - 1];
                let mut b = points[i];
                while a.distance(b) * radius > 3. {
                    let mid = (a + b).normalize();
                    if self.ground(mid.to_array())? > 0. {
                        a = mid;
                    } else {
                        b = mid;
                    }
                }
                // Keep one short crossing interval with sea on its far side.
                let mut contact = Vec::new();
                if a.distance(points[i - 1]) * radius > 1. {
                    contact.push(a);
                }
                if b.distance(points[i]) * radius > 1. {
                    contact.push(b);
                }
                exit = Some(i + usize::from(contact.first() == Some(&a)));
                points.splice(i..i, contact);
            }
            let mut z = Vec::with_capacity(points.len());
            let depth = 2. + 0.14 * width;
            for &p in &points {
                z.push((self.ground(p.to_array())? as f64 - depth).max(0.01));
            }
            // Lower both ends of a chord enough to accommodate its deepest
            // interior hollow. Never fill a valley or cut through sea level.
            let mut lower = vec![0f64; z.len()];
            let mut max_step = 0f64;
            let mut length = 0.;
            for (i, w) in points.windows(2).enumerate() {
                let dist = w[0].distance(w[1]) * radius;
                if !(0.001..=10000.).contains(&dist) {
                    return Ok(None);
                }
                max_step = max_step.max(dist);
                length += dist;
                let probes = (dist / 4.).ceil().clamp(2., 512.) as usize;
                let side = w[0].cross(w[1]).normalize() * ((width * 0.5 + 3. * depth) / radius);
                for j in 0..=probes {
                    let t = j as f64 / probes as f64;
                    let p = w[0].lerp(w[1], t).normalize();
                    let h = self
                        .ground(p.to_array())?
                        .min(self.ground((p - side).normalize().to_array())?)
                        .min(self.ground((p + side).normalize().to_array())?)
                        as f64;
                    let drop = mix(z[i], z[i + 1], t) - (h - depth).max(0.01);
                    lower[i] = lower[i].max(drop);
                    lower[i + 1] = lower[i + 1].max(drop);
                }
            }
            let mut knots = Vec::new();
            for (i, &p) in points.iter().enumerate() {
                previous = previous.min((z[i] - lower[i]).max(0.01));
                knots.push([p.x, p.y, p.z, previous]);
            }
            if let Some(upstream) = strips.last_mut() {
                upstream.knots.last_mut().unwrap()[3] = knots[0][3];
            }
            strips.push(BedStrip {
                from: c.from,
                to: c.to,
                graded: true,
                width_m: width,
                ramp_m: 3. * depth,
                knots,
            });
            c.directions = points.iter().map(|p| p.to_array()).collect();
            if let Some(i) = exit {
                c.directions.truncate(i + 1);
                length = points[..=i]
                    .windows(2)
                    .map(|p| p[0].distance(p[1]) * radius)
                    .sum();
            }
            c.spacing_m = max_step;
            c.length_m = length;
            channels.push(c);
        }
        strips.sort_by_key(|s| s.from);
        let banks = Banks {
            base: self.id().into(),
            strips,
        };
        let field = banks.compile(self)?;
        let mut flow = self.water_event(weather, None, &widths, Some((&field, &channels)))?;
        let mut coverage = Vec::new();
        let active: BTreeMap<_, _> = channels
            .iter()
            .filter_map(|c| flow.current(c.from).map(|s| (c.from, s.directions.len())))
            .collect();
        for c in &channels {
            if let Some(stream) = flow.course_current(c.from) {
                if c.to as usize == outlet {
                    let i = stream.level_m.len() - 1;
                    if stream.bed_m[i] >= 0. {
                        return Ok(None);
                    }
                    // Where the estuary opens, a confined normal depth
                    // would perch a sheet above the shore. Blend into the
                    // receiving sea over the last low shelf. The grade is
                    // an estimate of the free surface (0.5 m/km). Keep the
                    // reach's bulk transport velocity through the mixing
                    // zone. The visible film is no longer its cross-section.
                    stream.level_m[i] = 0.;
                    let mut distance = 0.;
                    for k in (1..i).rev() {
                        let p = |j| V::from_array(stream.directions[j]);
                        distance += radius * p(k).distance(p(k + 1));
                        if distance > 1000. || stream.bed_m[k] > 0.1 {
                            break;
                        }
                        let floor = stream.bed_m[k] as f64 + 0.01;
                        stream.level_m[k] = stream.level_m[k].min(
                            floor
                                .max(0.02 + 0.0005 * distance)
                                .max(stream.level_m[k + 1]),
                        );
                    }
                    stream.speed_m_s[i] = stream.speed_m_s[i - 1];
                }
                let strip = banks.strips.iter().find(|s| s.from == c.from).unwrap();
                coverage.push(self.support(&field, &banks, &active, strip, stream)?);
            }
        }
        Ok(Some(Course {
            coverage,
            banks,
            flow,
            links: channels.iter().map(|c| c.from).collect(),
        }))
    }
}

impl Terrain {
    fn support(
        &self,
        field: &BankField,
        banks: &Banks,
        active: &BTreeMap<u32, usize>,
        strip: &BedStrip,
        stream: &Current,
    ) -> Result<Support, Invalid> {
        let radius = field.radius_m();
        let half = strip.width_m * 0.5 + strip.ramp_m;
        let mut s = Support {
            cell: strip.from,
            intervals: stream.level_m.len() - 1,
            min_bank_m: f64::INFINITY,
            min_depth_m: f64::INFINITY,
            max_spacing_m: 0.,
            sea_contact: false,
            opening_stage_m: 0.,
            unresolved: Vec::new(),
        };
        let height = |p: V| -> Result<f64, Invalid> {
            let up = p.to_array();
            Ok(field.height(up, self.ground(up)?) as f64)
        };
        for (i, pair) in stream.directions.windows(2).enumerate() {
            let [a, b] = [V::from_array(pair[0]), V::from_array(pair[1])];
            let length = a.distance(b) * radius;
            let side = a.cross(b).normalize() * (half / radius);
            let count = (length / 4.).ceil().clamp(2., 512.) as usize;
            s.max_spacing_m = s.max_spacing_m.max(length / count as f64);
            let mut depth = f64::INFINITY;
            let mut bank = f64::INFINITY;
            let mut opening = 0f64;
            for k in 0..=count {
                let t = k as f64 / count as f64;
                let z = mix(stream.level_m[i], stream.level_m[i + 1], t);
                let p = a.lerp(b, t).normalize();
                depth = depth.min(z - height(p)?);
                // At a bend the inner shoulder can be inside the next
                // interval. Test only the outside of the union of sheets.
                for q in [(p - side).normalize(), (p + side).normalize()] {
                    let clearance = height(q)? - z;
                    if clearance < 0. && banks.inside_other(q, radius, strip.from, i, active) {
                        continue;
                    }
                    if clearance < 0. {
                        opening = opening.max(z);
                    } else {
                        bank = bank.min(clearance);
                    }
                }
            }
            s.min_depth_m = s.min_depth_m.min(depth);
            // A bank can open laterally into salt water before the
            // centre line crosses the shore. Only the immediately adjoining
            // interval qualifies, and only with a submerged shoulder.
            let mouth = i + 2 == s.intervals
                && stream.level_m[i + 2] == 0.
                && height((b - side).normalize())?.min(height((b + side).normalize())?) <= 0.;
            s.min_bank_m = s.min_bank_m.min(bank);
            s.opening_stage_m = s.opening_stage_m.max(opening);
            if (stream.level_m[i + 1] == 0. || mouth) && depth > 0. && opening <= 0.15 {
                s.sea_contact = true;
            } else if depth <= 0. || opening > 0. {
                s.unresolved.push(i);
            }
        }
        Ok(s)
    }
}

impl Banks {
    fn inside_other(
        &self,
        p: V,
        radius: f64,
        cell: u32,
        interval: usize,
        active: &BTreeMap<u32, usize>,
    ) -> bool {
        self.strips.iter().any(|strip| {
            let r = (strip.width_m * 0.5 + strip.ramp_m) / radius;
            let Some(&count) = active.get(&strip.from) else {
                return false;
            };
            strip.knots[..count].windows(2).enumerate().any(|(i, w)| {
                if cell == strip.from && i == interval {
                    return false;
                }
                let v = |q: [f64; 4]| V::new(q[0], q[1], q[2]);
                let a = v(w[0]);
                let axis = v(w[1]) - a;
                let t = sat((p - a).dot(axis) / axis.length_squared());
                p.distance_squared(a + t * axis) < r * r
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use splat_provider::Provider;

    #[test]
    fn coastal_course_follows_parent_across_weather_and_query_order() {
        // Measured body inputs from the 9354/p6 graph. No supplied path,
        // channel dimensions, storm, or placement overrides.
        let owner = 5137668740606745166;
        let recipe = Recipe::from_body(owner, 7366.724, 0.12).unwrap();
        let t = Planet::generate(owner, Source::local(recipe).unwrap()).unwrap();
        let air = conditions::Climate {
            seed: 4090570883,
            gravity: 12.5834,
            pressure_hpa: 975.774,
            temperature_c: 1.636,
            humidity: 80.,
            eddies: 12,
            projection_pct: 7.,
            jet: -0.8817170548582749,
            bands: 0.8817170548582749,
            spin: -0.8817170548582749,
        };
        let sky = conditions::Conditions::with_reservoir(
            &t,
            air,
            4,
            conditions::Reservoir::AirTemperature,
        )
        .unwrap();
        let head = center(200580).to_array();
        let outlet = t.watershed(head).unwrap().outlet;
        let wet = t.course(head, &sky).unwrap().unwrap();
        let raw: BTreeMap<_, _> = wet
            .banks
            .strips
            .iter()
            .map(|s| (s.from, s.width_m))
            .collect();
        let control = t.refined_runoff(&sky, None, &raw).unwrap();
        assert_eq!(wet.links.len(), 4);
        assert_eq!(wet.coverage.len(), wet.links.len());
        assert!(wet
            .coverage
            .iter()
            .all(|c| c.min_depth_m > 0. && c.min_bank_m >= 0. && c.unresolved.is_empty()));
        let mouth = wet.coverage.last().unwrap();
        assert!(mouth.sea_contact);
        assert!(mouth.opening_stage_m > 0. && mouth.opening_stage_m <= 0.15);
        let stages = &wet.flow.current(mouth.cell).unwrap().level_m;
        assert!(stages[stages.len() - 2] < 0.05);
        assert!(wet.coverage.iter().map(|c| c.intervals).sum::<usize>() <= 1024);
        let field = wet.banks.compile(&t).unwrap();
        let mut end = None;
        for &id in &wet.links {
            assert!(control.current(id).is_none());
            let c = wet.flow.current(id).unwrap();
            assert_eq!(wet.flow.reach(id).unwrap().outlet, outlet);
            assert_eq!(c.discharge_m3_s, wet.flow.reach(id).unwrap().discharge_m3_s);
            assert!(c.level_m.windows(2).all(|w| w[0] >= w[1]));
            assert!(c.speed_m_s.iter().all(|v| *v > 0.));
            if let Some(x) = end {
                assert_eq!(x, (c.directions[0], c.level_m[0]));
            }
            for (&p, &z) in c.directions.iter().zip(&c.bed_m) {
                let h = t.ground(p).unwrap();
                assert_eq!(field.height(p, h), z);
                assert_eq!(h > 0., z > 0.);
            }
            end = Some((*c.directions.last().unwrap(), *c.level_m.last().unwrap()));
        }
        assert_eq!(end.unwrap().1, 0.);
        let check = wet.flow.inspect(head).unwrap();
        assert!(check["residualM3"].as_f64().unwrap().abs() < 1e-10 * wet.flow.balance.rain_m3);
        // Same epoch, heat, spin, terrain and inherited sediments. Only
        // change the humidity input. Sample both banks at fixed intervals.
        let arid = conditions::Conditions::with_reservoir(
            &t,
            conditions::Climate {
                humidity: 25.,
                ..air
            },
            4,
            conditions::Reservoir::AirTemperature,
        )
        .unwrap();
        let less = t.course(head, &arid).unwrap().unwrap();
        assert_eq!(less.banks.compile(&t).unwrap().revision, field.revision);
        let moisture = |course: &Course| {
            let mut sum = 0.;
            let axis = V::from_array(head);
            let next = V::from_array(wet.flow.current(wet.links[0]).unwrap().directions[1]);
            let cross = axis.cross(next).normalize();
            for i in -160..=160 {
                let p = (axis * field.radius_m() + cross * (i as f64 * 0.25)).normalize();
                let g = t
                    .grains(p.to_array(), Some(&field), |c| {
                        let current = course.flow.current(c.deposit.cell)?;
                        let j = c.deposit.interval;
                        let levels = current.level_m.get(j..=j + 1)?;
                        Some(mix(levels[0], levels[1], c.t))
                    })
                    .unwrap();
                sum += g.moisture;
            }
            sum / 321.
        };
        let compare = |sky: &conditions::Conditions, course: &Course| {
            let p = sky.observe(0, head).unwrap().parcel;
            let q = course.flow.reach(200580).unwrap().discharge_m3_s;
            [p.tau, p.rain_kg_m2_day, q, moisture(course)]
        };
        let a = compare(&sky, &wet);
        let b = compare(&arid, &less);
        eprintln!(
            "humidity 80 -> 25, tau, rain kg/m²/day, flow m³/s, mean moisture {a:?} -> {b:?}"
        );
        assert!(a.iter().zip(b).all(|(x, y)| *x > y));
        let offshore = t
            .watersheds()
            .unwrap()
            .find(|c| {
                c.height_m < -100.
                    && t.surface_network()
                        .unwrap()
                        .main_stem(c.cell as usize)
                        .is_empty()
            })
            .unwrap();
        assert!(t.course(offshore.center, &sky).unwrap().is_none());
        let dry = t
            .course(center(outlet as usize).to_array(), &sky.without_clouds())
            .unwrap()
            .unwrap();
        assert_eq!(dry.banks.compile(&t).unwrap().revision, field.revision);
        assert!(dry.links.iter().all(|&id| dry.flow.current(id).is_none()));
        assert_eq!(dry.flow.balance.sea_m3, 0.);
        assert!(dry.coverage.is_empty());
        assert_eq!(moisture(&dry), 0.);
    }
}
