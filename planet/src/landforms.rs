//! Continuous Geologist layers in metres. Use the sampled quantities behind
//! the contours, so a display threshold never becomes a step in the mesh.
use super::*;

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Landforms {
    pub uplift_m: f64,
    pub orogen_m: f64,
    pub subsidence_m: f64,
    pub fill_m: f64,
    pub margin_m: f64,
    pub loose_m: f64,
    pub depression_m: f64,
    pub sediment: f64,
    pub rift: f64,
    pub grain: f64,
    pub smooth_floor: f64,
    pub ridge: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excavation: Option<Excavation>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Excavation {
    pub removed_m: f64,
    pub talus_m: f64,
    pub exposure: f64,
}

impl Observation {
    /// Planet Lab surface.js with the plate processes available here.
    /// Dry substrate only. A snow or sea-ice overlay needs a dated water
    /// observation. The fourth byte is data, never opacity.
    pub fn dry_materials(&self) -> [u8; 4] {
        let geology = &self.landforms;
        let igneous = sat(0.35 * geology.rift);
        let volcanic = (255. * igneous * (1. - 0.85 * sat(geology.loose_m / 130.))).round() as u8;
        let exposed = 255 - volcanic;
        // Relief uses the broad classification. The material sees the
        // resulting surface at the observation's requested footprint.
        let loose = geology.sediment_at(self.height_m, self.erosion_m)
            * (1. - geology.excavation.as_ref().map_or(0., |e| e.exposure));
        let sediment = (f64::from(exposed) * loose).round() as u8;
        [volcanic, exposed - sediment, sediment, 0]
    }
}

impl Landforms {
    /// A two-parent estimate for eroded debris, not a mineral assay.
    pub fn estimated_basalt(&self) -> f64 {
        sat(0.12 + 0.62 * self.rift + 0.18 * self.grain - 0.09 * self.ridge)
    }

    fn sediment_at(&self, h: f64, delta: f64) -> f64 {
        sat(0.15
            + 0.43 * (-h.abs() / 450.).exp()
            + (delta + self.loose_m) / 125.
            + 0.22 * self.grain)
    }

    pub(super) fn classify(mut self, crust: &plates::Crust, h: f64, delta: f64, cut: f64) -> Self {
        self.rift = crust.rift;
        self.grain = crust.grain;
        // Dry substrate term from Geologist's surface.js before ice and
        // hydrological overlays. Accumulation and scour have opposite signs.
        let deposit = delta + self.loose_m;
        self.sediment = self.sediment_at(h, delta);
        // Below-spill interiors and thick deposits get progressively less
        // relief. A freshly incised wall can expose the rock again.
        let wall =
            smooth((cut - 5.) / 45.) * smooth((self.fill_m + self.margin_m - self.loose_m) / 8.);
        let settled = smooth(self.depression_m / 30.)
            .max(smooth(deposit / 100.))
            .max(smooth(self.fill_m / 200.));
        self.smooth_floor = settled * (1. - wall);
        self.ridge = smooth(
            self.orogen_m / 750.
                + 0.45 * self.uplift_m / 500.
                + 0.6 * crust.convergence
                + 0.35 * crust.rift
                + (-self.margin_m / 100.).max(0.),
        )
        .max(wall);
        self
    }

    pub(super) fn displacement(&self, noise: &Noise, metres: V, h: f64, footprint: f64) -> f64 {
        self.bands(noise, metres, h, footprint, 480., 8)
    }

    /// The long bands follow the regional geology. Shorter features use
    /// the local Q8 grade and fall line, with no per-page seed or view axis.
    pub(super) fn fine(
        &self,
        noise: &Noise,
        metres: V,
        h: f64,
        footprint: f64,
        grade: f64,
        fall: V,
    ) -> f64 {
        let base = self.bands(noise, metres, h, footprint, 60., 5);
        if footprint >= 12. || self.smooth_floor >= 1. || h <= 2. {
            return base;
        }
        let at = |v: V| noise.at(v.x, v.y, v.z);
        let resolve = |pitch: f64| 1. - smooth(footprint / pitch - 0.5);
        let exposed = (1. - self.sediment) * (1. - self.smooth_floor);
        let mut extra = 0.;

        // Average along the tangent, then narrow the troughs. Adjoining
        // queries share the same field even as the gradient turns.
        let rills = smooth((grade - 0.025) / 0.14) * resolve(2.4);
        if rills > 0. {
            let p = metres / 2.4;
            let n = (at(p - fall * 0.8) + 2. * at(p) + at(p + fall * 0.8)) * 0.25;
            extra += rills * (0.06 + 0.16 * self.sediment) * (0.08 - n.min(0.).powi(2));
        }

        // Differential resistance in exposed beds. Warp the elevation of
        // each bed slowly across the hillside. Smooth steps preserve a
        // continuous surface and leave the midpoint of each ledge intact.
        let strata = smooth(self.fill_m / 60.)
            * smooth((grade - 0.08) / 0.24)
            * (1. - self.rift.clamp(0., 1.))
            * resolve((1.4 / grade.max(0.01)).min(8.));
        if strata > 0. {
            let level = (h + 2.8 * at(metres / 48.)) / 1.4;
            let t = level - level.floor();
            extra += strata * 1.12 * (smooth((t - 0.24) / 0.52) - t);
        }

        // Soft grains on loose material, narrow joints on intact rock.
        // Keep the finest contribution in centimetres even at high elevation.
        let grain = resolve(0.72);
        if grain > 0. {
            let n = at(metres / 0.72);
            let joint = smooth(1. - n.abs() / 0.16);
            extra += grain * mix(0.021 * n, 0.044 * n + 0.046 * (0.14 - joint), exposed);
        }
        let chips = resolve(0.28);
        if chips > 0. {
            let n = at(metres / 0.28);
            extra += chips * (0.008 + 0.015 * exposed) * mix(n, 0.31 - n.abs(), self.ridge);
        }
        base + (1. - self.smooth_floor) * extra
    }

    fn bands(
        &self,
        noise: &Noise,
        metres: V,
        h: f64,
        footprint: f64,
        mut pitch: f64,
        count: usize,
    ) -> f64 {
        if self.smooth_floor >= 1. || h <= 0. {
            return 0.;
        }
        // Rounded fractional Brownian motion on loose ground. Blend toward
        // folded noise for exposed rock. The slope budget is independent of
        // altitude, so lifting a plateau does not roughen its floor.
        let strength =
            (1. - self.smooth_floor) * mix(0.036, 0.009, self.sediment) * (1. + 1.25 * self.ridge);
        let mut point = metres / pitch;
        let mut sum = 0.;
        for _ in 0..count {
            let weight = 1. - smooth(footprint / pitch - 0.5);
            if weight <= 0. {
                break;
            }
            let n = noise.at(point.x, point.y, point.z);
            let ridge = 0.31 - (n * n + 0.0004).sqrt();
            sum += pitch * weight * mix(n, ridge, 0.85 * self.ridge);
            // Rotate each octave around a non-cardinal axis. Warp the next
            // octave by the coarser sample, never by a face or tile index.
            let V { x, y, z } = point;
            point = V::new(
                2. * x - 2. * y + z,
                x + 2. * y + 2. * z,
                -2. * x - y + 2. * z,
            ) * (2.2 / 3.)
                + V::new(13.1, 7.3, 29.)
                + V::new(0.32, -0.18, 0.21) * n;
            pitch /= 2.2;
        }
        // Preserve the sign of the surveyed shore and taper into the datum.
        let limit = h * 0.75;
        let change = sum * strength * smooth(h / 12.);
        change * limit / limit.hypot(change)
    }
}

/// Dimensionless local evidence for placement. This describes the shape
/// of a dry hollow. It makes no claim about perennial water or flow.
#[derive(Debug, Default, Serialize)]
pub struct SiteRelief {
    pub shelter: f64,
    pub bank: f64,
}

impl Terrain {
    /// One fixed stencil per habitat survey, independent of the view filter.
    /// Use body directions so adjacent charts agree on support across edges.
    pub fn site_relief(&self, direction: [f64; 3]) -> Result<Option<SiteRelief>, Invalid> {
        self.site_relief_on(direction, None)
    }

    pub fn site_relief_on(
        &self,
        direction: [f64; 3],
        banks: Option<&crate::BankField>,
    ) -> Result<Option<SiteRelief>, Invalid> {
        if !matches!(
            self.recipe.relief_model,
            Some(ReliefModel::Prepared(_) | ReliefModel::Joined(_) | ReliefModel::Mosaic(_))
        ) {
            return Ok(None);
        }
        let ground = |up| -> Result<f64, Invalid> {
            let z = self.ground(up)?;
            Ok(f64::from(banks.map_or(z, |b| b.height(up, z))))
        };
        let h = ground(direction)?;
        if h <= 0. {
            return Ok(None);
        }
        let up = V::from_array(direction);
        let east = if up.y.abs() > 0.999999 { V::X } else { V::Y }
            .cross(up)
            .normalize();
        let north = up.cross(east);
        let radius = self.recipe.radius_km * 1000.;
        Ok(Some(site_shape(|x, y| {
            let p = (radius * up + x * east + y * north).normalize();
            Ok(ground(p.to_array())? - h)
        })?))
    }
}

fn site_shape(
    mut rise: impl FnMut(f64, f64) -> Result<f64, Invalid>,
) -> Result<SiteRelief, Invalid> {
    // Test for a pair of banks with an open axis across them. A single
    // scarp, a planar slope and a circular pit all fail this test.
    let mut section = |r: f64| -> Result<(f64, f64), Invalid> {
        let d = r * std::f64::consts::FRAC_1_SQRT_2;
        let mut banks = [0.; 4];
        let mut grade = 0.0_f64;
        for (i, (x, y)) in [(r, 0.), (d, d), (0., r), (-d, d)].into_iter().enumerate() {
            let a = rise(x, y)?;
            let b = rise(-x, -y)?;
            banks[i] = a.min(b).max(0.) / r;
            grade = grade.max((a - b).abs() / (2. * r));
        }
        let cross = (banks[0] - banks[2]).abs().max((banks[1] - banks[3]).abs());
        Ok((smooth((cross - 0.004) / 0.035), grade))
    };
    let (wide, _) = section(90.)?;
    let (local, grade) = section(18.)?;
    let bank = smooth((grade - 0.04) / 0.24);
    Ok(SiteRelief {
        shelter: wide * (0.35 + 0.65 * local) * (1. - bank),
        bank,
    })
}

#[test]
fn relief_distinguishes_open_wash_from_slope_and_pit() {
    for f in [0., 0.17, 1.2] {
        let wash = site_shape(|x, y| Ok(0.1 * (x * f64::cos(f) + y * f64::sin(f)).abs())).unwrap();
        assert!(wash.shelter > 0.85 && wash.bank == 0.);
    }
    assert_eq!(site_shape(|x, y| Ok(x.hypot(y))).unwrap().shelter, 0.);
    assert_eq!(site_shape(|x, _| Ok(x.max(0.))).unwrap().shelter, 0.);
    let slope = site_shape(|x, _| Ok(0.32 * x)).unwrap();
    assert_eq!((slope.shelter, slope.bank), (0., 1.));
}

#[test]
fn centimetre_bands_respect_ground_and_filter() {
    let noise = Noise::new(22);
    let forms = Landforms::default();
    let p = V::new(1234., 45., 897.);
    let sample = |f: &Landforms, width| f.fine(&noise, p, 101., width, 0.25, V::X);
    assert_ne!(sample(&forms, 0.), forms.bands(&noise, p, 101., 0., 60., 5));
    assert_eq!(sample(&forms, 4.), forms.bands(&noise, p, 101., 4., 60., 5));
    assert_eq!(
        sample(
            &Landforms {
                smooth_floor: 1.,
                ..Default::default()
            },
            0.
        ),
        0.
    );
    assert_eq!(forms.fine(&noise, p, 0., 0., 0.25, V::X), 0.);
}
