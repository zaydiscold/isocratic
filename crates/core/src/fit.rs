//! Separates merged peaks by fitting one curve to each, all at once, on a shared straight baseline.
//!
//! The curve is the exponentially modified Gaussian, a Gaussian with an exponential tail. It has
//! been the usual description of a chromatographic peak since Grushka, Anal. Chem. 1972, 44, 1733.

/// One fitted peak. Times are in minutes, the area in signal units times minutes.
#[derive(Clone, Copy, Debug)]
pub struct Curve {
    pub area: f64,
    pub centre: f64,
    pub sigma: f64,
    /// Length of the exponential tail.
    pub tau: f64,
}

const TAIL: (f64, f64) = (-4.0, 2.1);

pub struct Fit {
    pub curves: Vec<Curve>,
    /// Baseline at the first time, and its slope per minute.
    pub base: (f64, f64),
    /// Root mean square of what the curves leave unexplained.
    pub left_over: f64,
}

/// exp(x²)·erfc(x) for x of zero or more. A series up to 2.5, a continued fraction beyond.
fn erfcx(x: f64) -> f64 {
    let root_pi = std::f64::consts::PI.sqrt();
    if x < 2.5 {
        let (mut term, mut sum, mut n) = (x, x, 0.0);
        while term > 1e-17 * sum {
            n += 1.0;
            term *= 2.0 * x * x / (2.0 * n + 1.0);
            sum += term;
        }
        (x * x).exp() - 2.0 / root_pi * sum
    } else {
        let mut f = x;
        for n in (1..=(400.0 / (x * x)) as u32 + 8).rev() {
            f = x + n as f64 / 2.0 / f;
        }
        1.0 / (root_pi * f)
    }
}

impl Curve {
    pub fn at(&self, t: f64) -> f64 {
        let (z, k) = ((t - self.centre) / self.sigma, self.sigma / self.tau);
        if z < -12.0 || z * k - 0.5 * k * k > 40.0 && z > 12.0 {
            return 0.0;
        }
        let x = (k - z) / std::f64::consts::SQRT_2;
        let bell = (-0.5 * z * z).exp() / 2.0;
        // Both forms are the same function. Each is used where it cannot overflow.
        let y = if x >= 0.0 { bell * erfcx(x) } else { (0.5 * k * k - z * k).exp() - bell * erfcx(-x) };
        self.area * y / self.tau
    }

    /// How the curve changes with ln area, centre, ln sigma and ln (tau / sigma), at one time.
    fn slopes(&self, t: f64) -> [f64; 4] {
        let (a, s, u, f) = (self.area, self.sigma, t - self.centre, self.at(t));
        let tau = self.tau;
        let z = u / s;
        let bell = a * (-0.5 * z * z).exp() / (s * (2.0 * std::f64::consts::PI).sqrt());
        // The curve is a Gaussian passed through a first-order lag, so tau·f' + f = bell, and
        // widening the Gaussian acts like diffusion: df/dsigma = sigma·f''.
        let first = (bell - f) / tau;
        let second = (-u / (s * s) * bell - first) / tau;
        let by_tau = f * (u / (tau * tau) - 1.0 / tau - s * s / tau.powi(3)) + bell * s * s / tau.powi(3);
        [f, -first, s * s * second + tau * by_tau, tau * by_tau]
    }

    /// Time and height of the top.
    pub fn top(&self) -> (f64, f64) {
        let (mut a, mut b) = (self.centre - self.sigma, self.centre + 2.0 * self.sigma + self.tau);
        while b - a > 1e-7 * self.sigma {
            let (c, d) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if self.at(c) < self.at(d) { a = c } else { b = d }
        }
        ((a + b) / 2.0, self.at((a + b) / 2.0))
    }

    /// Distances from the top to where the curve falls to this part of its height, before and after.
    pub fn sides(&self, part: f64) -> (f64, f64) {
        let (top, height) = self.top();
        let reach = |way: f64| {
            let (mut near, mut far) = (0.0, self.sigma);
            while self.at(top + way * far) > part * height {
                near = far;
                far *= 1.5;
            }
            for _ in 0..50 {
                let mid = (near + far) / 2.0;
                if self.at(top + way * mid) > part * height { near = mid } else { far = mid }
            }
            (near + far) / 2.0
        };
        (reach(-1.0), reach(1.0))
    }

    fn numbers(&self) -> [f64; 4] {
        [self.area.ln(), self.centre, self.sigma.ln(), (self.tau / self.sigma).ln()]
    }

    fn from(p: &[f64]) -> Curve {
        let sigma = p[2].exp();
        Curve { area: p[0].exp(), centre: p[1], sigma, tau: sigma * p[3].exp() }
    }
}

/// Levenberg-Marquardt on the sum of all curves plus a straight baseline. Gives nothing back when
/// it cannot settle.
pub fn separate(t: &[f64], y: &[f64], first: &[Curve]) -> Option<Fit> {
    let (n, m) = (t.len(), first.len());
    let size = 4 * m + 2;
    if n < 3 * size || first.iter().any(|c| !(c.area > 0.0 && c.sigma > 0.0 && c.tau > 0.0)) {
        return None;
    }
    let mut p: Vec<f64> = first.iter().flat_map(|c| c.numbers()).collect();
    let slope = (y[n - 1] - y[0]) / (t[n - 1] - t[0]);
    p.extend([y[0], slope]);
    let model = |p: &[f64]| -> Vec<f64> {
        let curves: Vec<Curve> = p[..4 * m].chunks(4).map(Curve::from).collect();
        t.iter().map(|x| curves.iter().map(|c| c.at(*x)).sum::<f64>() + p[4 * m] + p[4 * m + 1] * (x - t[0])).collect()
    };
    let cost = |f: &[f64]| f.iter().zip(y).map(|(a, b)| (a - b).powi(2)).sum::<f64>();
    let mut now = model(&p);
    let mut best = cost(&now);
    let (mut damp, mut calm) = (1e-3, 0);
    for _ in 0..200 {
        // One column of slopes per number, from the formulas in `slopes`.
        let mut slopes = vec![vec![0.0; n]; 4 * m];
        for k in 0..m {
            let c = Curve::from(&p[4 * k..4 * k + 4]);
            for (i, x) in t.iter().enumerate() {
                for (j, v) in c.slopes(*x).into_iter().enumerate() {
                    slopes[4 * k + j][i] = v;
                }
            }
        }
        slopes.push(vec![1.0; n]);
        slopes.push(t.iter().map(|x| x - t[0]).collect());
        let gap: Vec<f64> = y.iter().zip(&now).map(|(a, b)| a - b).collect();
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let grid: Vec<Vec<f64>> = (0..size).map(|i| (0..size).map(|j| if j <= i { dot(&slopes[i], &slopes[j]) } else { 0.0 }).collect()).collect();
        let side: Vec<f64> = slopes.iter().map(|s| dot(s, &gap)).collect();
        let mut better = false;
        while damp < 1e9 {
            let mut a: Vec<Vec<f64>> = (0..size).map(|i| (0..size).map(|j| if j <= i { grid[i][j] } else { grid[j][i] }).collect()).collect();
            for (i, row) in a.iter_mut().enumerate() {
                row[i] += damp * row[i].max(1e-12);
            }
            if let Some(move_by) = solve(a, side.clone()) {
                let mut q: Vec<f64> = p.iter().zip(&move_by).map(|(a, b)| a + b).collect();
                for (new, old) in q[..4 * m].chunks_mut(4).zip(p.chunks(4)) {
                    // Short steps, so one bad guess cannot throw a curve out of reach.
                    let width = old[2].exp();
                    new[1] = new[1].clamp(old[1] - width, old[1] + width);
                    for j in [0, 2, 3] {
                        new[j] = new[j].clamp(old[j] - 0.7, old[j] + 0.7);
                    }
                    // Tails between none worth the name and eight times the width of the peak.
                    new[3] = new[3].clamp(TAIL.0, TAIL.1);
                }
                let f = model(&q);
                let c = cost(&f);
                if c.is_finite() && c < best {
                    calm = if (best - c) < 1e-7 * best { calm + 1 } else { 0 };
                    (p, now, best) = (q, f, c);
                    damp = (damp / 5.0).max(1e-12);
                    better = true;
                    break;
                }
            }
            damp *= 4.0;
        }
        if !better || calm >= 3 {
            break;
        }
    }
    let curves: Vec<Curve> = p[..4 * m].chunks(4).map(Curve::from).collect();
    let inside = |c: &Curve| c.centre > t[0] && c.centre < t[n - 1] && c.area.is_finite() && c.sigma < t[n - 1] - t[0];
    curves.iter().all(inside).then(|| Fit { curves, base: (p[4 * m], p[4 * m + 1]), left_over: (best / (n - size) as f64).sqrt() })
}

/// Gaussian elimination with row swaps.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let top = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[top][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, top);
        b.swap(c, top);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            if f != 0.0 {
                let (upper, lower) = a.split_at_mut(r);
                for k in c..n {
                    lower[0][k] -= f * upper[c][k];
                }
                b[r] -= f * b[c];
            }
        }
    }
    for c in (0..n).rev() {
        let sum: f64 = (c + 1..n).map(|k| a[c][k] * b[k]).sum();
        b[c] = (b[c] - sum) / a[c][c];
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Values from SciPy's erfcx.
    #[test]
    fn matches_scipy() {
        for (x, want) in [(0.0, 1.0), (0.5, 0.6156903441929259), (1.0, 0.427583576155807), (2.4999, 0.21081379904521053), (2.5, 0.2108063640611436), (3.0, 0.17900115118138998), (4.0, 0.1369994576250614), (5.0, 0.11070463773306861), (30.0, 0.018795888861416751)] {
            assert!((erfcx(x) / want - 1.0).abs() < 1e-11, "{x}: {} {want}", erfcx(x));
        }
    }

    #[test]
    fn slopes_match_small_steps() {
        for tau in [0.004, 0.03, 0.2] {
            let c = Curve { area: 3.0, centre: 2.0, sigma: 0.05, tau };
            let p = c.numbers();
            for i in 0..60 {
                let t = 1.8 + i as f64 * 0.01;
                for (j, got) in c.slopes(t).into_iter().enumerate() {
                    let (mut a, mut b) = (p, p);
                    a[j] -= 1e-5;
                    b[j] += 1e-5;
                    let want = (Curve::from(&b).at(t) - Curve::from(&a).at(t)) / 2e-5;
                    assert!((got - want).abs() < 1e-4 * c.top().1 * if j == 1 { 20.0 } else { 1.0 }, "tau {tau} t {t} number {j}: {got} {want}");
                }
            }
        }
    }

    #[test]
    fn finds_two_merged_peaks_again() {
        let truth = [Curve { area: 5.0, centre: 4.0, sigma: 0.05, tau: 0.04 }, Curve { area: 0.4, centre: 4.22, sigma: 0.055, tau: 0.03 }];
        let t: Vec<f64> = (0..900).map(|i| 3.6 + i as f64 / 600.0).collect();
        let y: Vec<f64> = t.iter().map(|x| truth.iter().map(|c| c.at(*x)).sum::<f64>() + 0.3 + 0.1 * (x - 3.6)).collect();
        let guess = [Curve { area: 4.0, centre: 4.02, sigma: 0.06, tau: 0.03 }, Curve { area: 1.0, centre: 4.25, sigma: 0.06, tau: 0.03 }];
        let fit = separate(&t, &y, &guess).unwrap();
        for (a, b) in fit.curves.iter().zip(&truth) {
            assert!((a.area / b.area - 1.0).abs() < 1e-4 && (a.centre - b.centre).abs() < 1e-5, "{a:?} {b:?} left over {}", fit.left_over);
        }
    }
}
