//! An example sequence for trying the app: methylxanthines in coffee and tea.
//! Every number is generated here. None of it was measured.
//! `libm::exp` gives the same bits on every platform, which the standard one does not.
use crate::model::{Signal, Spectra};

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
        // Theophylline reads low here on purpose, to show a failed check. The first amount anybody sees is caffeine, which is fine.
        DemoRun { file: "14 Check 10 mg per L", role: "check", amount: Some(10.0), amounts: [10.0, 8.2, 10.0, 10.0], seed: 24 },
    ]
}

/// Example spectra: bands of (middle, width, height) in nm. The compounds have their maxima where the
/// real ones do, roughly. The rest are inventions.
type Bands = &'static [(f64, f64, f64)];
const COLOUR: [Bands; 4] = [
    &[(204.0, 11.0, 1.7), (229.0, 9.0, 0.35), (272.0, 13.0, 1.0)],
    &[(203.0, 11.0, 1.9), (271.0, 13.5, 1.0)],
    &[(203.0, 12.0, 4.5), (228.0, 10.0, 1.6), (279.0, 9.5, 1.0)],
    &[(205.0, 12.0, 2.3), (228.0, 9.0, 0.45), (273.0, 14.0, 1.0)],
];
/// The early polar material and the small unknowns, in the order of their times.
const OTHERS: [Bands; 6] = [
    &[(208.0, 14.0, 2.2), (262.0, 18.0, 1.0)],
    &[(210.0, 12.0, 1.5), (284.0, 15.0, 1.0)],
    &[(216.0, 11.0, 1.2), (259.0, 14.0, 1.0)],
    &[(217.0, 12.0, 0.9), (242.0, 9.0, 0.6), (296.0, 14.0, 0.8), (325.0, 15.0, 1.2)],
    &[(217.0, 12.0, 0.8), (240.0, 9.0, 0.6), (298.0, 14.0, 0.8), (327.0, 15.0, 1.3)],
    &[(225.0, 10.0, 1.0), (310.0, 20.0, 1.1), (268.0, 14.0, 0.6)],
];
/// Hidden under the catechin of the green tea. It absorbs next to nothing at 273 nm, so the trace
/// recorded there gives no hint of it. Only the spectra do.
const HIDDEN: (f64, f64, f64, Bands) = (6.10, 0.07, 95.0, &[(222.0, 9.0, 0.7), (352.0, 15.0, 1.0)]);

fn light(bands: Bands, nm: f64) -> f64 {
    bands.iter().map(|(m, w, h)| h * libm::exp(-0.5 * ((nm - m) / w) * ((nm - m) / w))).sum()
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
    /// The trace at 273 nm, and spectra that agree with it.
    pub fn recorded(&self) -> (Signal, Spectra) {
        let mut parts = vec![];
        let signal = self.trace(&mut parts);
        (signal, self.spectra(&parts))
    }

    pub fn signal(&self) -> Signal {
        self.trace(&mut vec![])
    }

    /// `parts` collects what the trace is the sum of: what comes out, and last the ground it stands on.
    fn trace(&self, parts: &mut Vec<(Option<Bands>, Vec<f64>)>) -> Signal {
        let mut r = Random(self.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        (0..20).for_each(|_| {
            r.uniform();
        });
        let step = 0.004;
        let n = 3000;
        let mut v = vec![0.0; n];
        let load = 1.0 + 0.006 * r.normal();
        let shift = 0.008 * r.normal();
        let mut add = |t0: f64, area: f64, w: f64, tau: f64, bands: Option<Bands>| {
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
            v.iter_mut().zip(&shape).for_each(|(a, s)| *a += s * area / sum);
            if area != 0.0 {
                parts.push((bands, shape.iter().map(|s| s * area / sum).collect()));
            }
        };
        for c in 0..4 {
            let load = load * (1.0 + 0.008 * r.normal());
            add(COMPOUNDS[c].1 + shift, self.amounts[c] * GAIN[c] * load, WIDTH[c], TAIL[c], Some(COLOUR[c]));
        }
        if self.role == "unknown" {
            // Early polar material and a few small unknowns, as in a real extract.
            for ((t, a, w), bands) in [(1.92, 210.0, 0.09), (2.31, 96.0, 0.08), (2.86, 28.0, 0.07), (4.61, 13.0, 0.07), (7.18, 19.0, 0.09), (9.63, 11.0, 0.11)].into_iter().zip(OTHERS) {
                let a = a * (0.6 + 0.8 * r.uniform());
                add(t + shift, a, w, 0.03, Some(bands));
            }
        }
        add(1.28, 9.0, 0.03, 0.02, None);
        add(1.38, -14.0, 0.03, 0.03, None);
        let (mut drift, slope) = (0.0, 0.05 + 0.02 * r.uniform());
        for (i, a) in v.iter_mut().enumerate() {
            drift = 0.995 * drift + 0.0009 * r.normal();
            *a += 1.8 + slope * i as f64 * step + drift + 0.012 * r.normal();
        }
        parts.push((None, (0..n).map(|i| 1.8 + slope * i as f64 * step).collect()));
        Signal { name: "DAD 273 nm".into(), units: "mAU".into(), start_min: 0.0, step_min: step, values: v, ..Signal::default() }
    }
    /// Every second point of the trace, from 210 to 450 nm.
    fn spectra(&self, parts: &[(Option<Bands>, Vec<f64>)]) -> Spectra {
        let (times, wavelengths, step) = (1500, 121, 0.008);
        let nm = |j: usize| 210.0 + 2.0 * j as f64;
        let mut sum = vec![0f64; times * wavelengths];
        let mut put = |line: &dyn Fn(usize) -> f64, colour: &dyn Fn(f64) -> f64| {
            let colour: Vec<f64> = (0..wavelengths).map(|j| colour(nm(j))).collect();
            for (i, row) in sum.chunks_exact_mut(wavelengths).enumerate() {
                let much = line(i);
                if much.abs() > 1e-9 {
                    row.iter_mut().zip(&colour).for_each(|(v, c)| *v += much * c);
                }
            }
        };
        for (bands, line) in parts {
            match bands {
                Some(b) => put(&|i| line[2 * i], &|x| light(b, x) / light(b, 273.0)),
                // The solvent absorbs more the shorter the wavelength.
                None => put(&|i| line[2 * i], &|x| 0.5 + 0.5 * libm::exp((273.0 - x) / 40.0)),
            }
        }
        if self.file.ends_with("Green tea") {
            let (t, w, area, bands) = HIDDEN;
            // A plain bell: area in mAU·s over its width in seconds gives the height.
            let high = area / (w * 60.0 * 2.506_628_274_631);
            put(&|i| { let z = (i as f64 * step - t) / w; high * libm::exp(-0.5 * z * z) }, &|x| light(bands, x));
        }
        let mut r = Random(self.seed.wrapping_mul(0xD6E8_FEB8_6659_FD93) | 1);
        (0..20).for_each(|_| {
            r.uniform();
        });
        let values = sum.into_iter().map(|v| (v + 0.05 * (r.uniform() + r.uniform() + r.uniform() + r.uniform() - 2.0) * 1.732) as f32).collect();
        Spectra { units: "mAU".into(), start_min: 0.0, step_min: step, times, start_nm: 210.0, step_nm: 2.0, wavelengths, values, ..Spectra::default() }
    }
}
