//! Shape-only detail estimate. Measure how much of the projected surface
//! distribution a Gaussian with the same mean and variance would lose.
//! Positions can use any consistent unit. The result is dimensionless.

/// Two RMS amplitudes, quantized to 0..7. None means no valid surface.
pub fn fit(triangles: &[[[f64; 3]; 3]]) -> Option<[u8; 2]> {
    let mut total = 0.;
    let mut mean = [0.; 3];
    let mut faces = Vec::new();
    for t in triangles {
        let [a, b, c] = *t;
        let u: [_; 3] = std::array::from_fn(|i| b[i] - a[i]);
        let v: [_; 3] = std::array::from_fn(|i| c[i] - a[i]);
        let mut area = 0.;
        for i in 0..3 {
            let j = (i + 1) % 3;
            area += (u[i] * v[j] - u[j] * v[i]).powi(2);
        }
        let area = area.sqrt();
        if !area.is_finite() {
            return None;
        }
        if area == 0. {
            continue;
        }
        for i in 0..3 {
            mean[i] += area * (a[i] + b[i] + c[i]) / 3.;
        }
        total += area;
        faces.push((t, area));
    }
    if total <= 0. || !total.is_finite() {
        return None;
    }
    let mut power = [0.; 2];
    let mut axes = 0;
    for (axis, center) in mean.into_iter().enumerate() {
        let center = center / total;
        // Exact variance of a uniform triangle along this axis.
        let mut variance = 0.;
        for &(t, area) in &faces {
            let [x, y, z] = t.map(|p| p[axis] - center);
            variance += area * ((x + y + z).powi(2) + x * x + y * y + z * z) / 12.;
        }
        let sigma = (variance / total).sqrt();
        if sigma <= 0. || !sigma.is_finite() {
            continue;
        }
        axes += 1;
        // Integrate projected triangle area into a 32-bin marginal.
        // Splitting a flat face into more triangles preserves the signal.
        let mut hist = [0.; 32];
        for &(t, area) in &faces {
            let mut q = t.map(|p| 16. + 4. * (p[axis] - center) / sigma);
            q.sort_by(f64::total_cmp);
            let [a, b, c] = q;
            let mut last = 0.;
            for i in (a as usize).min(31)..=(c as usize).min(31) {
                let x = (i + 1) as f64;
                let f = if i == 31 || x >= c {
                    1.
                } else if x <= a {
                    0.
                } else if x < b {
                    (x - a).powi(2) / ((b - a) * (c - a))
                } else {
                    1. - (c - x).powi(2) / ((c - b) * (c - a))
                };
                hist[i] += area * (f - last);
                last = f;
            }
        }
        // Only six Fourier coefficients are needed per direction.
        for (band, frequencies) in [[3., 4., 5.], [8., 10., 12.]].iter().enumerate() {
            for k in frequencies {
                let w = k * std::f64::consts::TAU / 32.;
                let mut re = (-0.5 * (4. * w).powi(2)).exp();
                let mut im = 0.;
                for (i, h) in hist.iter().enumerate() {
                    let (s, c) = ((i as f64 - 15.5) * w).sin_cos();
                    re -= c * h / total;
                    im += s * h / total;
                }
                power[band] += re * re + im * im;
            }
        }
    }
    if axes == 0 {
        return None;
    }
    Some(power.map(|p| {
        (14. * (p / (3. * axes as f64)).sqrt().sqrt())
            .round()
            .min(7.) as u8
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shape_and_units() {
        let t = [[0., 0., 0.], [2., 0., 0.], [0., 2., 0.]];
        let a = fit(&[t]).unwrap();
        let m = [1., 1., 0.];
        assert_eq!(fit(&[[t[0], t[1], m], [t[0], m, t[2]]]), Some(a));
        assert_eq!(fit(&[t.map(|p| p.map(|v| 3. * v + 17.))]), Some(a));
        assert_ne!(fit(&[t, t.map(|[x, y, z]| [x + 9., y, z])]), Some(a));
        assert_eq!(fit(&[[t[0]; 3]]), None);
        assert_eq!(fit(&[[[f64::NAN; 3]; 3]]), None);
    }
}
