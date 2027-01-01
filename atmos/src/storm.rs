//! Sparse convection superimposed on a separate background survey.
//! A prescribed front samples a great circle through its centre. Longitudes
//! wrap on the sphere and orientation is transported along the course.
use crate::{Column, Stream};
use serde::Deserialize;
use weather_grid::V;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StormBand {
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub bearing_deg: f64,
    pub warm_side: i8,
    pub spacing_m: f64,
    pub count: u32,
    pub linked: bool,
    pub salt: u32,
}

/// Emit geographic cloud-field v2 rows. Link indices are local to this band.
/// A terminal or isolated cell points to itself, so it has no connecting bank.
impl StormBand {
    pub fn cells(
        &self,
        seed: u32,
        radius_m: f64,
        ground_m: f64,
        column: Column,
    ) -> Result<Vec<[f64; 11]>, &'static str> {
        if !(1..=128).contains(&self.count)
            || !(100_000.0..=20_000_000.).contains(&radius_m)
            || !(4_000.0..=32_000.).contains(&self.spacing_m)
            || self.count as f64 * self.spacing_m > radius_m * std::f64::consts::PI
            || !(-90.0..=90.).contains(&self.latitude_deg)
            || !(-180.0..=180.).contains(&self.longitude_deg)
            || !(0.0..=360.).contains(&self.bearing_deg)
            || !matches!(self.warm_side, -1 | 1)
        {
            return Err("invalid convection band");
        }
        let base = ground_m + column.base_m;
        let depth = column.top_m - column.base_m;
        if !(1.0..=18000.).contains(&base)
            || !(1000.0..=20400. - base).contains(&depth)
            || !(0.00001..=1e5).contains(&column.tau)
            || !(0.0..=1.).contains(&column.spread)
        {
            return Err("invalid convective sounding");
        }
        let (lat, lon) = (
            self.latitude_deg.to_radians(),
            self.longitude_deg.to_radians(),
        );
        let (s, c) = self.bearing_deg.to_radians().sin_cos();
        let center = V::new(lon.cos() * lat.cos(), lat.sin(), lon.sin() * lat.cos());
        let east = V::new(-lon.sin(), 0., lon.cos());
        let along = east.cross(center) * c + east * s;
        let across = center.cross(along);
        let mut rng = Stream(seed ^ self.salt);
        let mut cells = Vec::new();
        for i in 0..self.count {
            let age = 0.26 + 0.56 * rng.next();
            let step = self.spacing_m / radius_m;
            let distance =
                (i as f64 - (self.count - 1) as f64 * 0.5 + 0.3 * (rng.next() - 0.5)) * step;
            let bend = (0.5 * (rng.next() - 0.5) + (0.5 - age) * self.warm_side as f64) * step;
            let up = (center * distance.cos() + along * distance.sin()) * bend.cos()
                + across * bend.sin();
            let axis = along * distance.cos() - center * distance.sin();
            let longitude = up.z.atan2(up.x);
            let east = V::new(-longitude.sin(), 0., longitude.cos());
            let bearing = axis
                .dot(east)
                .atan2(axis.dot(east.cross(up)))
                .to_degrees()
                .rem_euclid(360.);
            let grown = (0.3 + 1.45 * age).min(1.) * (0.87 + 0.13 * rng.next());
            let next = if self.linked && i + 1 < self.count {
                i + 1
            } else {
                i
            };
            cells.push([
                up.y.atan2(up.x.hypot(up.z)).to_degrees(),
                longitude.to_degrees(),
                bearing,
                self.warm_side as f64,
                next as f64,
                base,
                base + depth * grown,
                age,
                column.spread,
                if self.linked { self.spacing_m } else { 0. },
                column.tau * grown,
            ]);
        }
        Ok(cells)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_band_crosses_the_dateline_at_physical_spacing() {
        let mut band = StormBand {
            latitude_deg: 0.,
            longitude_deg: 179.99,
            bearing_deg: 90.,
            warm_side: 1,
            spacing_m: 16000.,
            count: 5,
            linked: true,
            salt: 77,
        };
        let column = Column {
            kind: "Tower",
            base_m: 750.,
            top_m: 12000.,
            tau: 15.,
            fraction: 1.,
            center: 0.5,
            free: 0.7,
            spread: 0.9,
        };
        let sample = |radius, seed| band.cells(seed, radius, 300., column).unwrap();
        let a = sample(6371000., 42);
        assert_ne!(a, sample(6371000., 41));
        let b = sample(3000000., 42);
        assert_eq!(a, sample(6371000., 42));
        for (rows, radius) in [(&a, 6371000.), (&b, 3000000.)] {
            assert!(rows[0][1] > 179. && rows[4][1] < -179.);
            for (i, row) in rows.iter().enumerate() {
                assert_eq!(row[4], (i + 1).min(4) as f64);
                assert_eq!(row[5], 1050.);
                assert!((row[2] - 90.).abs() < 1e-7);
                assert!(row[6] <= 12300.);
            }
            let span = (360. + rows[4][1] - rows[0][1]).to_radians() * radius;
            assert!((span - 64000.).abs() < 5000.);
        }
        band.linked = false;
        assert!(band
            .cells(42, 6371000., 0., column)
            .unwrap()
            .iter()
            .enumerate()
            .all(|(i, r)| r[4] == i as f64 && r[9] == 0.));
        band.count = 129;
        assert!(band.cells(42, 6371000., 0., column).is_err());
    }
}
