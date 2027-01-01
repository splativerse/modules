//! Water balance for a supplied interval. Planet owns the basin topology.
//! All volumes use liquid water equivalent. These study rates are estimates.

#[derive(Clone, Copy, Debug, Default)]
pub struct Weather {
    pub rain_kg_m2_day: f64,
    pub snow_kg_m2_day: f64,
    pub temp_c: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Runoff {
    pub rain_m3: f64,
    pub snow_m3: f64,
    pub melt_m3: f64,
    pub snow_end_m3: f64,
    pub infiltration_m3: f64,
    pub runoff_m3: f64,
}

impl Weather {
    /// Degree-day melt from deposits.js, bounded by available water.
    /// Apply rivers.js's runoff coefficient only to the liquid fraction.
    pub fn runoff(self, area_m2: f64, days: f64, snow_start_m3: f64) -> Runoff {
        let scale = area_m2 * days / 1000.;
        let rain_m3 = self.rain_kg_m2_day * scale;
        let snow_m3 = self.snow_kg_m2_day * scale;
        let available = snow_start_m3 + snow_m3;
        let melt_m3 = available.min(1.7 * self.temp_c.max(0.) * scale);
        let liquid = rain_m3 + melt_m3;
        let runoff_m3 = liquid * 0.32;
        Runoff {
            rain_m3,
            snow_m3,
            melt_m3,
            snow_end_m3: available - melt_m3,
            infiltration_m3: liquid - runoff_m3,
            runoff_m3,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lake {
    pub level_m: f64,
    pub evaporation_m3: f64,
    pub storage_m3: f64,
    pub excess_m3: f64,
}

/// Integrate the area below a trial level. Charge a prescribed evaporation
/// depth only on wetted area. Process terraces from the floor to the saddle.
/// Equal-height terraces share the same water level. An unbounded terminal
/// basin can retain water above its highest sample.
pub fn fill(
    beds: &[(f64, f64)], // ascending (elevation m, horizontal area m²)
    spill_m: Option<f64>,
    available_m3: f64,
    evaporation_m: f64,
) -> Option<Lake> {
    let mut level_m = beds.first()?.0;
    if !available_m3.is_finite()
        || available_m3 < 0.
        || !evaporation_m.is_finite()
        || evaporation_m < 0.
        || beds
            .iter()
            .any(|&(h, a)| !h.is_finite() || !a.is_finite() || a <= 0.)
        || beds.windows(2).any(|p| p[0].0 > p[1].0)
        || spill_m.is_some_and(|z| !z.is_finite() || z < beds[beds.len() - 1].0)
    {
        return None;
    }
    let mut area = 0.;
    let mut left = available_m3;
    let mut evaporation_m3 = 0.;
    for (i, &(height, cell_area)) in beds.iter().enumerate() {
        if left <= 0. {
            break;
        }
        area += cell_area;
        let loss = left.min(cell_area * evaporation_m);
        evaporation_m3 += loss;
        left -= loss;
        let next = beds.get(i + 1).map(|b| b.0).or(spill_m);
        let volume = next.map_or(left, |top| left.min((top - height) * area));
        level_m = height + volume / area;
        left -= volume;
    }
    Some(Lake {
        level_m: if left > 0. { spill_m? } else { level_m },
        evaporation_m3,
        storage_m3: (available_m3 - evaporation_m3 - left).max(0.),
        excess_m3: left,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_is_stored_then_melts_once() {
        let snow = Weather {
            temp_c: -3.,
            snow_kg_m2_day: 4.,
            ..Weather::default()
        };
        let frozen = snow.runoff(1000., 0.5, 1.);
        assert_eq!(frozen.snow_end_m3, 3.);
        assert_eq!(frozen.runoff_m3, 0.);
        let thaw = Weather {
            temp_c: 2.,
            rain_kg_m2_day: 2.,
            ..Weather::default()
        };
        let day = thaw.runoff(1000., 1., frozen.snow_end_m3);
        assert_eq!(day.melt_m3, 3.);
        assert_eq!(day.snow_end_m3, 0.);
        assert_eq!(day.infiltration_m3 + day.runoff_m3, 5.);
        assert_eq!(thaw.runoff(1000., 1., day.snow_end_m3).melt_m3, 0.);
    }

    #[test]
    fn only_water_above_the_sill_escapes() {
        assert!(fill(&[], None, 0., 0.).is_none());
        let beds = [(10., 2.), (11., 4.), (11., 2.)];
        let lake = |water| fill(&beds, Some(12.), water, 0.25).unwrap();
        assert_eq!(lake(0.).level_m, 10.);
        assert_eq!(lake(1.5).level_m, 10.5);
        assert_eq!(lake(8.).level_m, 11.5);
        assert_eq!(lake(12.).excess_m3, 0.);
        let full = lake(15.);
        assert_eq!(full.level_m, 12.);
        assert_eq!(full.storage_m3, 10.);
        assert_eq!(full.evaporation_m3, 2.);
        assert_eq!(full.excess_m3, 3.);
        let terminal = fill(&beds, None, 20., 0.25).unwrap();
        assert_eq!(terminal.level_m, 13.);
        assert_eq!(terminal.excess_m3, 0.);
    }
}
