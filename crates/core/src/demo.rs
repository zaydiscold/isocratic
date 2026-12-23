//! A made-up sequence for trying the app: methylxanthines in coffee and tea.
//! Every number is generated here. None of it was measured.
//! `libm::exp` gives the same bits on every platform, which the standard one does not.
use crate::model::Signal;

pub struct DemoRun {
    pub file: &'static str,
    pub role: &'static str,
    pub amount: Option<f64>,
    amounts: [f64; 4],
    seed: u64,
}

pub const COMPOUNDS: [(&str, f64); 4] = [("Theobromine", 3.92), ("Theophylline", 5.36), ("Catechin", 6.02), ("Caffeine", 8.47)];
/// Area per mg/L, in mAU·s.
const GAIN: [f64; 4] = [21.4, 24.8, 8.9, 27.6];
const WIDTH: [f64; 4] = [0.052, 0.066, 0.074, 0.093];
const TAIL: [f64; 4] = [0.020, 0.024, 0.045, 0.034];

pub fn runs() -> Vec<DemoRun> {
    let std = |file, a: f64, seed| DemoRun { file, role: "standard", amount: Some(a), amounts: [a; 4], seed };
    let run = |file, role, amounts, seed| DemoRun { file, role, amount: None, amounts, seed };
    vec![
        run("01 Blank", "blank", [0.0; 4], 11),
        std("02 Standard 1 mg per L", 1.0, 12),
        std("03 Standard 2.5 mg per L", 2.5, 13),
        std("04 Standard 5 mg per L", 5.0, 14),
        std("05 Standard 10 mg per L", 10.0, 15),
        std("06 Standard 25 mg per L", 25.0, 16),
        std("07 Standard 50 mg per L", 50.0, 17),
        DemoRun { file: "08 Check 10 mg per L", role: "check", amount: Some(10.0), amounts: [10.0; 4], seed: 18 },
        run("09 Filter coffee", "unknown", [1.4, 0.0, 6.2, 41.8], 19),
        run("10 Decaf coffee", "unknown", [0.9, 0.0, 5.1, 1.6], 20),
        run("11 Black tea", "unknown", [2.3, 0.35, 18.7, 21.9], 21),
        run("12 Green tea", "unknown", [1.2, 0.2, 38.4, 16.3], 22),
        run("13 Cocoa", "unknown", [44.6, 0.0, 22.5, 4.1], 23),
        // Caffeine reads low here on purpose, to show a failed check.
        DemoRun { file: "14 Check 10 mg per L", role: "check", amount: Some(10.0), amounts: [10.0, 10.0, 10.0, 8.2], seed: 24 },
    ]
}

struct Random(u64);
impl Random {
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        (0..12).map(|_| self.uniform()).sum::<f64>() - 6.0
    }
}

impl DemoRun {
    pub fn signal(&self) -> Signal {
        let mut r = Random(self.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        (0..20).for_each(|_| {
            r.uniform();
        });
        let step = 0.004;
        let n = 3000;
        let mut v = vec![0.0; n];
        let load = 1.0 + 0.006 * r.normal();
        let shift = 0.008 * r.normal();
        let mut add = |t0: f64, area: f64, w: f64, tau: f64| {
            // A Gaussian passed through a first-order tail, normalised so its area is exact.
            let mut shape = vec![0.0; n];
            let (mut y, k) = (0.0, libm::exp(-step / tau));
            for (i, s) in shape.iter_mut().enumerate() {
                let z = (i as f64 * step - t0 + tau) / w;
                let g = libm::exp(-0.5 * z * z);
                y = k * y + (1.0 - k) * g;
                *s = y;
            }
            let sum: f64 = shape.iter().sum::<f64>() * step * 60.0;
            v.iter_mut().zip(shape).for_each(|(a, s)| *a += s * area / sum);
        };
        for c in 0..4 {
            let load = load * (1.0 + 0.008 * r.normal());
            add(COMPOUNDS[c].1 + shift, self.amounts[c] * GAIN[c] * load, WIDTH[c], TAIL[c]);
        }
        if self.role == "unknown" {
            // Early polar material and a few small unknowns, as in a real extract.
            for (t, a, w) in [(1.92, 210.0, 0.09), (2.31, 96.0, 0.08), (2.86, 28.0, 0.07), (4.61, 13.0, 0.07), (7.18, 19.0, 0.09), (9.63, 11.0, 0.11)] {
                let a = a * (0.6 + 0.8 * r.uniform());
                add(t + shift, a, w, 0.03);
            }
        }
        add(1.28, 9.0, 0.03, 0.02);
        add(1.38, -14.0, 0.03, 0.03);
        let (mut drift, slope) = (0.0, 0.05 + 0.02 * r.uniform());
        for (i, a) in v.iter_mut().enumerate() {
            drift = 0.995 * drift + 0.0009 * r.normal();
            *a += 1.8 + slope * i as f64 * step + drift + 0.012 * r.normal();
        }
        Signal { name: "DAD 273 nm".into(), units: "mAU".into(), start_min: 0.0, step_min: step, values: v, ..Signal::default() }
    }
}
