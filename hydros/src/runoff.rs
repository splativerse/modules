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

/// Minimum storage before water supplied at the head can cross every
/// downstream sill, assuming no side exits and a rectangular channel.
/// Walk from tail to head. Nested depressions share a single water level.
/// Segment lengths are measured from the previous station (zero at head).
pub fn channel_capacity(
    stations: impl DoubleEndedIterator<Item = (f64, f64)>,
    width_m: f64,
) -> Option<f64> {
    let mut reverse = stations.rev();
    let (mut bed, mut length) = reverse.next()?;
    if !width_m.is_finite() || width_m <= 0. || !bed.is_finite() {
        return None;
    }
    let mut sill = bed;
    let mut volume = 0.;
    for (up, next) in reverse {
        if !up.is_finite() || length <= 0. || !length.is_finite() {
            return None;
        }
        let depth = sill - bed;
        // Integrate positive depth along the linear bed. When the bed
        // crosses the surface, only the submerged triangle contributes.
        let average = if up <= sill {
            0.5 * (depth + (sill - up))
        } else {
            0.5 * depth * (depth / (up - bed))
        };
        volume += average * length * width_m;
        sill = sill.max(up);
        bed = up;
        length = next;
    }
    (length == 0. && volume.is_finite()).then_some(volume)
}

#[test]
fn channel_sills_use_nested_and_partially_wet_sections_once() {
    let capacity = |h: &[f64]| {
        channel_capacity(
            h.iter()
                .enumerate()
                .map(|(i, &z)| (z, if i == 0 { 0. } else { 10. })),
            2.,
        )
        .unwrap()
    };
    assert_eq!(capacity(&[3., 2., 1.]), 0.);
    // Sill at 2. First bank is wet for 5 m, then 10 m to the crest.
    assert_eq!(capacity(&[4., 0., 2., 1.]), 30.);
    assert_eq!(capacity(&[4., 0., 1., 0., 2.]), 90.);
    assert!(channel_capacity([(1., 0.), (2., 0.)].into_iter(), 1.).is_none());
}

/// Steady reference depth for a rectangular channel. Equate downslope
/// gravity g A S to drag C P v² with A = width * depth, wetted perimeter
/// P = width + 2 depth and mean velocity v = discharge / A. This is an
/// appearance estimate. It does not add volume to the event budget.
pub fn normal_depth(discharge: f64, width: f64, grade: f64, gravity: f64) -> Option<f64> {
    if [discharge, width, grade, gravity]
        .into_iter()
        .any(|v| !v.is_finite() || v <= 0.)
    {
        return None;
    }
    const DRAG: f64 = 0.01;
    let a = DRAG * (discharge / width).powi(2) / (gravity * grade * width);
    // At the upper bound, each term in a*(width+2*d) is at most d³/2.
    let mut high = (2. * a * width).cbrt().max(2. * a.sqrt());
    if !high.is_finite() || high <= 0. {
        return None;
    }
    let mut low = 0.;
    for _ in 0..48 {
        let d = 0.5 * (low + high);
        if d * d * d < a * (width + 2. * d) {
            low = d;
        } else {
            high = d;
        }
    }
    Some(high)
}

/// Use the same unresolved freshwater ice cover as the thermal reservoir.
/// Covered channels can still transport water beneath the surface.
pub fn ice_cover(air_c: f32) -> f32 {
    super::reservoir(air_c)[0]
}

#[test]
fn current_uses_gravity_and_wetted_perimeter() {
    for q in [0.003, 1., 200.] {
        let d = normal_depth(q, 3., 0.005, 9.81).unwrap();
        let v = q / (3. * d);
        assert!((9.81 * 3. * d * 0.005 / (0.01 * (3. + 2. * d) * v * v) - 1.).abs() < 1e-12);
        assert!(normal_depth(q, 3., 0.005, 3.).unwrap() > d);
    }
    assert_eq!(normal_depth(0., 3., 0.005, 9.81), None);
    assert_eq!(normal_depth(1., 3., 0., 9.81), None);
    assert_eq!(ice_cover(-2.), 1.);
    assert_eq!(ice_cover(2.), 0.);
}
