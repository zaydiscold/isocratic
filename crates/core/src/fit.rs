//! Separates merged peaks by fitting one curve to each, all at once. The drawn baseline is taken
//! out first, and the fit may only move it by as much as the calm trace beside the peaks wanders.
//!
//! The curve is the exponentially modified Gaussian, a Gaussian with an exponential tail. It has
//! been the usual description of a chromatographic peak since Grushka, Anal. Chem. 1972, 44, 1733.
use libm::{exp, log}; // The same digits on every machine and in the browser.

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
    /// Root mean square of what the curves leave unexplained.
    pub left_over: f64,
}

/// exp(x²)·erfc(x) for x of zero or more, from the ratios of polynomials in Moshier's Cephes library.
fn erfcx(x: f64) -> f64 {
    let ratio = |top: &[f64], bottom: &[f64], x: f64| {
        let sum = |c: &[f64], first: f64| c.iter().fold(first, |v, c| v * x + c);
        sum(top, 0.0) / sum(bottom, 1.0)
    };
    if x < 1.0 {
        let erf = x * ratio(&[9.60497373987051638749, 9.00260197203842689217e1, 2.23200534594684319226e3, 7.00332514112805075473e3, 5.55923013010394962768e4],
            &[3.35617141647503099647e1, 5.21357949780152679795e2, 4.59432382970980127987e3, 2.26290000613890934246e4, 4.92673942608635921086e4], x * x);
        exp(x * x) * (1.0 - erf)
    } else if x < 8.0 {
        ratio(&[2.46196981473530512524e-10, 5.64189564831068821977e-1, 7.46321056442269912687, 4.86371970985681366614e1, 1.96520832956077098242e2, 5.26445194995477358631e2, 9.34528527171957607540e2, 1.02755188689515710272e3, 5.57535335369399327526e2],
            &[1.32281951154744992508e1, 8.67072140885989742329e1, 3.54937778887819891062e2, 9.75708501743205489753e2, 1.82390916687909736289e3, 2.24633760818710981792e3, 1.65666309194161350182e3, 5.57535340817727675546e2], x)
    } else {
        ratio(&[5.64189583547755073984e-1, 1.27536670759978104416, 5.01905042251180477414, 6.16021097993053585195, 7.40974269950448939160, 2.97886665372100240670],
            &[2.26052863220117276590, 9.39603524938001434673, 1.20489539808096656605e1, 1.70814450747565897222e1, 9.60896809063285878198, 3.36907645100081516050], x)
    }
}

/// Where one curve is more than nothing: from this point on, its values or its slopes.
struct Reach<T> {
    from: usize,
    v: T,
}

/// Sum of products where two columns overlap. Four sums side by side, which a processor does at once.
fn dot(a: &Reach<&[f64]>, b: &Reach<&[f64]>) -> f64 {
    let (from, to) = (a.from.max(b.from), (a.from + a.v.len()).min(b.from + b.v.len()));
    if from >= to {
        return 0.0;
    }
    let (a, b) = (&a.v[from - a.from..to - a.from], &b.v[from - b.from..to - b.from]);
    let mut sums = [0.0; 4];
    let (x, y) = (a.chunks_exact(4), b.chunks_exact(4));
    let rest: f64 = x.remainder().iter().zip(y.remainder()).map(|(a, b)| a * b).sum();
    for (p, q) in x.zip(y) {
        for k in 0..4 {
            sums[k] += p[k] * q[k];
        }
    }
    sums[0] + sums[1] + sums[2] + sums[3] + rest
}

impl Curve {
    pub fn at(&self, t: f64) -> f64 {
        let (z, k) = ((t - self.centre) / self.sigma, self.sigma / self.tau);
        if z < -12.0 || z * k - 0.5 * k * k > 40.0 && z > 12.0 {
            return 0.0;
        }
        let x = (k - z) / std::f64::consts::SQRT_2;
        let bell = exp(-0.5 * z * z) / 2.0;
        // Both forms are the same function. Each is used where it cannot overflow.
        let y = if x >= 0.0 { bell * erfcx(x) } else { exp(0.5 * k * k - z * k) - bell * erfcx(-x) };
        self.area * y / self.tau
    }

    /// The curve at every one of these times, leaving out where it is below 1e-16 of itself.
    fn along(&self, t: &[f64]) -> Reach<Vec<f64>> {
        let k = self.sigma / self.tau;
        let last = self.centre + self.sigma * (9.0f64).max(38.0 / k + 0.5 * k);
        let (from, to) = (t.partition_point(|x| *x < self.centre - 9.0 * self.sigma), t.partition_point(|x| *x <= last));
        Reach { from, v: t[from..to].iter().map(|x| self.at(*x)).collect() }
    }

    /// How the curve changes with ln area, centre, ln sigma and ln (tau / sigma), at a time where it is `f`.
    fn slopes(&self, t: f64, f: f64) -> [f64; 4] {
        let (a, s, u) = (self.area, self.sigma, t - self.centre);
        let tau = self.tau;
        let z = u / s;
        let bell = a * exp(-0.5 * z * z) / (s * (2.0 * std::f64::consts::PI).sqrt());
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
            // Far from zero, times cannot be told apart any finer than this.
            if c <= a || d >= b {
                break;
            }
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
        [log(self.area), self.centre, log(self.sigma), log(self.tau / self.sigma)]
    }

    fn from(p: &[f64]) -> Curve {
        let sigma = exp(p[2]);
        Curve { area: exp(p[0]), centre: p[1], sigma, tau: sigma * exp(p[3]) }
    }
}

/// How much neighbours may differ, as natural logarithms: width, and tail length against width.
/// Peaks side by side in one run have nearly the same width. Tails vary more.
const ALIKE: [(usize, f64); 2] = [(2, 0.25), (3, 1.0)];

/// Levenberg-Marquardt on the sum of all curves, on a trace whose baseline has been taken out.
/// `noise` is the standard deviation of one point: it sets how much the likeness of neighbours
/// counts, which matters where noise hides the difference and not where the trace is clear. The
/// baseline may still shift and tilt, by about `sway`. Gives nothing back when it cannot settle.
pub fn separate(t: &[f64], y: &[f64], first: &[Curve], noise: f64, sway: f64) -> Option<Fit> {
    let (n, m) = (t.len(), first.len());
    let size = 4 * m + 2;
    if n < 3 * size || first.iter().any(|c| !(c.area > 0.0 && c.sigma > 0.0 && c.tau > 0.0)) {
        return None;
    }
    let mut p: Vec<f64> = first.iter().flat_map(|c| c.numbers()).collect();
    p.extend([0.0, 0.0]);
    // The value of each curve by itself, and all of them with the baseline.
    let model = |p: &[f64]| -> (Vec<Reach<Vec<f64>>>, Vec<f64>) {
        let each: Vec<Reach<Vec<f64>>> = p[..4 * m].chunks(4).map(|q| Curve::from(q).along(t)).collect();
        let mut all: Vec<f64> = t.iter().map(|x| p[4 * m] + p[4 * m + 1] * (x - t[0])).collect();
        for c in &each {
            all[c.from..].iter_mut().zip(&c.v).for_each(|(a, v)| *a += v);
        }
        (each, all)
    };
    let misses = |f: &[f64]| f.iter().zip(y).map(|(a, b)| (a - b).powi(2)).sum::<f64>();
    let pull = ALIKE.map(|(j, s)| (j, (noise / s).powi(2)));
    let pairs = || (1..m).flat_map(|k| pull.map(|(j, w)| (4 * (k - 1) + j, 4 * k + j, w)));
    let hold = [(4 * m, (noise / sway.max(1e-300)).powi(2)), (4 * m + 1, (noise * (t[n - 1] - t[0]) / sway.max(1e-300)).powi(2))];
    let cost = |f: &[f64], p: &[f64]| misses(f) + pairs().map(|(i, j, w)| w * (p[j] - p[i]).powi(2)).sum::<f64>() + hold.iter().map(|(i, w)| w * p[*i].powi(2)).sum::<f64>();
    let (mut each, mut now) = model(&p);
    let line = [vec![1.0; n], t.iter().map(|x| x - t[0]).collect()];
    let mut best = cost(&now, &p);
    let (mut damp, mut calm) = (1e-3, 0);
    for _ in 0..200 {
        // One column of slopes per number, from the formulas in `slopes`.
        let steep: Vec<Reach<[Vec<f64>; 4]>> = each.iter().zip(p.chunks(4)).map(|(e, q)| {
            let (c, mut v) = (Curve::from(q), [(); 4].map(|_| vec![0.0; e.v.len()]));
            for (i, (x, f)) in t[e.from..].iter().zip(&e.v).enumerate() {
                for (j, d) in c.slopes(*x, *f).into_iter().enumerate() {
                    v[j][i] = d;
                }
            }
            Reach { from: e.from, v }
        }).collect();
        let columns: Vec<Reach<&[f64]>> = steep.iter().flat_map(|r| r.v.iter().map(|v| Reach { from: r.from, v: &v[..] })).chain(line.iter().map(|v| Reach { from: 0, v: &v[..] })).collect();
        let gap: Vec<f64> = y.iter().zip(&now).map(|(a, b)| a - b).collect();
        let mut grid: Vec<Vec<f64>> = (0..size).map(|i| (0..size).map(|j| if j <= i { dot(&columns[i], &columns[j]) } else { 0.0 }).collect()).collect();
        let mut side: Vec<f64> = columns.iter().map(|c| dot(c, &Reach { from: 0, v: &gap })).collect();
        for (i, j, w) in pairs() {
            grid[i][i] += w;
            grid[j][j] += w;
            grid[j][i] -= w;
            side[i] += w * (p[j] - p[i]);
            side[j] -= w * (p[j] - p[i]);
        }
        for (i, w) in hold {
            grid[i][i] += w;
            side[i] -= w * p[i];
        }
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
                    let width = exp(old[2]);
                    new[1] = new[1].clamp(old[1] - width, old[1] + width);
                    for j in [0, 2, 3] {
                        new[j] = new[j].clamp(old[j] - 0.7, old[j] + 0.7);
                    }
                    // Tails between none worth the name and eight times the width of the peak.
                    new[3] = new[3].clamp(TAIL.0, TAIL.1);
                }
                let (parts, f) = model(&q);
                let c = cost(&f, &q);
                if c.is_finite() && c < best {
                    calm = if (best - c) < 1e-7 * best { calm + 1 } else { 0 };
                    (p, each, now, best) = (q, parts, f, c);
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
    curves.iter().all(inside).then(|| Fit { curves, left_over: (misses(&now) / (n - size) as f64).sqrt() })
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
        for (x, want) in [(0.0, 1.0), (0.5, 0.6156903441929259), (1.0, 0.427583576155807), (2.4999, 0.21081379904521053), (2.5, 0.2108063640611436), (3.0, 0.17900115118138998), (4.0, 0.1369994576250614), (5.0, 0.11070463773306861), (0.99999, 0.42758630829139194), (7.9999, 0.06998602786220023), (8.0, 0.06998516620088094), (30.0, 0.018795888861416751)] {
            assert!((erfcx(x) / want - 1.0).abs() < 1e-14, "{x}: {} {want}", erfcx(x));
        }
    }

    #[test]
    fn slopes_match_small_steps() {
        for tau in [0.004, 0.03, 0.2] {
            let c = Curve { area: 3.0, centre: 2.0, sigma: 0.05, tau };
            let p = c.numbers();
            for i in 0..60 {
                let t = 1.8 + i as f64 * 0.01;
                for (j, got) in c.slopes(t, c.at(t)).into_iter().enumerate() {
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
        let y: Vec<f64> = t.iter().map(|x| truth.iter().map(|c| c.at(*x)).sum::<f64>() + 0.003 + 0.001 * (x - 3.6)).collect();
        let guess = [Curve { area: 4.0, centre: 4.02, sigma: 0.06, tau: 0.03 }, Curve { area: 1.0, centre: 4.25, sigma: 0.06, tau: 0.03 }];
        let fit = separate(&t, &y, &guess, 1e-6, 0.01).unwrap();
        for (a, b) in fit.curves.iter().zip(&truth) {
            assert!((a.area / b.area - 1.0).abs() < 1e-4 && (a.centre - b.centre).abs() < 1e-5, "{a:?} {b:?} left over {}", fit.left_over);
        }
    }
}
