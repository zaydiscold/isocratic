//! Calibration curves, back-calculation and detection limits.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    #[default]
    Linear,
    /// A line forced through the origin.
    LinearZero,
    Quadratic,
    /// One level, injected as often as wanted: the mean response per amount.
    OnePoint,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Weight {
    #[serde(rename = "none")]
    None,
    #[default]
    #[serde(rename = "1/x")]
    X,
    #[serde(rename = "1/x2")]
    X2,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fit {
    /// Response = c0 + c1 x + c2 x².
    pub coefficients: [f64; 3],
    /// None for a single level, which has no line to lie on.
    pub r2: Option<f64>,
    /// Detection and quantitation limits, 3.3 and 10 standard errors over the slope. An estimate
    /// from this very curve, and only for a straight line.
    pub lod: Option<f64>,
    pub loq: Option<f64>,
    pub low: f64,
    pub high: f64,
}

/// Weighted least squares. Needs one more level than the curve has terms, except for one point.
pub fn fit(points: &[(f64, f64)], curve: Curve, weight: Weight) -> Result<Fit, String> {
    let p: Vec<(f64, f64)> = points.iter().copied().filter(|(x, y)| x.is_finite() && y.is_finite()).collect();
    if curve == Curve::OnePoint {
        let used: Vec<(f64, f64)> = p.into_iter().filter(|(x, _)| *x > 0.0).collect();
        if used.is_empty() {
            return Err("This needs a standard with an amount above zero".into());
        }
        let factor = used.iter().map(|(x, y)| y / x).sum::<f64>() / used.len() as f64;
        if !(factor > 0.0) {
            return Err("The response does not rise with the amount".into());
        }
        let (low, high) = used.iter().fold((f64::MAX, 0.0f64), |(a, b), (x, _)| (a.min(*x), b.max(*x)));
        return Ok(Fit { coefficients: [0.0, factor, 0.0], r2: None, lod: None, loq: None, low, high });
    }
    if weight != Weight::None && p.iter().any(|(x, _)| *x <= 0.0) {
        return Err("Weighting needs every amount to be above zero".into());
    }
    let powers: &[i32] = match curve {
        Curve::Linear => &[0, 1],
        Curve::LinearZero => &[1],
        _ => &[0, 1, 2],
    };
    let mut levels: Vec<f64> = p.iter().map(|q| q.0).collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup();
    if levels.len() <= powers.len() {
        let hint = if levels.len() == 1 && levels[0] > 0.0 { ". For a single standard, choose one point" } else { "" };
        return Err(format!("This curve needs at least {} different amounts{hint}", powers.len() + 1));
    }
    let top = levels[levels.len() - 1];
    let w = |x: f64| match weight {
        Weight::None => 1.0,
        Weight::X => 1.0 / x,
        Weight::X2 => 1.0 / (x * x),
    };
    // Amounts are scaled to 0..1 so the squares stay well behaved.
    let k = powers.len();
    let mut a = [[0.0f64; 4]; 3];
    for &(x, y) in &p {
        let u = x / top;
        for i in 0..k {
            for j in 0..k {
                a[i][j] += w(x) * u.powi(powers[i] + powers[j]);
            }
            a[i][3] += w(x) * u.powi(powers[i]) * y;
        }
    }
    for i in 0..k {
        let pivot = (i..k).max_by(|&m, &n| a[m][i].abs().total_cmp(&a[n][i].abs())).unwrap_or(i);
        a.swap(i, pivot);
        if a[i][i].abs() < 1e-300 {
            return Err("These points do not define a curve".into());
        }
        for r in 0..k {
            if r != i {
                let f = a[r][i] / a[i][i];
                let row = a[i];
                a[r].iter_mut().zip(row).for_each(|(v, q)| *v -= f * q);
            }
        }
    }
    let mut c = [0.0; 3];
    for i in 0..k {
        c[powers[i] as usize] = a[i][3] / a[i][i] / top.powi(powers[i]);
    }
    let sw: f64 = p.iter().map(|q| w(q.0)).sum();
    let mean = p.iter().map(|q| w(q.0) * q.1).sum::<f64>() / sw;
    let left: f64 = p.iter().map(|&(x, y)| w(x) * (y - at(&c, x)).powi(2)).sum();
    let all: f64 = p.iter().map(|&(x, y)| w(x) * (y - mean).powi(2)).sum();
    // The scatter that matters for a limit is the scatter at the lowest level.
    let low = levels[0];
    let spread = (p.len() > k).then(|| (left / (p.len() - k) as f64 / w(low)).sqrt());
    let limit = |m: f64| spread.filter(|_| c[1] > 0.0 && curve != Curve::Quadratic).map(|s| m * s / c[1]);
    if at(&c, top) <= at(&c, low) {
        return Err("The response does not rise with the amount".into());
    }
    Ok(Fit { coefficients: c, r2: Some(if all > 0.0 { 1.0 - left / all } else { 1.0 }), lod: limit(3.3), loq: limit(10.0), low, high: top })
}

fn at(c: &[f64; 3], x: f64) -> f64 {
    c[0] + c[1] * x + c[2] * x * x
}

impl Fit {
    pub fn response(&self, x: f64) -> f64 {
        at(&self.coefficients, x)
    }

    /// The amount that gives this response, on the rising part of the curve. None above its top.
    pub fn amount(&self, y: f64) -> Option<f64> {
        let [a, b, c] = self.coefficients;
        if c == 0.0 {
            return (b != 0.0).then(|| (y - a) / b);
        }
        let d = b * b - 4.0 * c * (a - y);
        // Both forms are the same root. Each is exact where the other subtracts two near equal numbers.
        (d >= 0.0).then(|| if b > 0.0 { 2.0 * (y - a) / (b + d.sqrt()) } else { (d.sqrt() - b) / (2.0 * c) })
    }

    /// Whether the curve has its top below the highest standard, or its bottom above the lowest. A
    /// response near there stands for two amounts.
    pub fn turns(&self) -> bool {
        self.bend().is_some()
    }

    /// What is wrong with the shape of the curve, in plain words.
    pub fn bend(&self) -> Option<&'static str> {
        let [_, b, c] = self.coefficients;
        let at = -b / (2.0 * c);
        if c < 0.0 && at < self.high {
            Some("This curve turns down again within the range of the standards. A straight line or fewer standards will serve better")
        } else if c > 0.0 && at > self.low {
            Some("This curve falls before it rises, within the range of the standards. A straight line will serve better")
        } else {
            None
        }
    }
}
