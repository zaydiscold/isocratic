use isocratic_core::{integrate::*, io::*, model::Signal};

fn trace(peaks: &[(f64, f64, f64)], drift: f64) -> Signal {
    // Repeatable pseudo-random noise, about 0.01 units.
    let mut r = 1u64;
    let values = (0..6000)
        .map(|i| {
            let t = i as f64 * 0.005;
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let e = ((r >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.035;
            5.0 + drift * t + e + peaks.iter().map(|(c, h, w)| h * (-0.5 * ((t - c) / w).powi(2)).exp()).sum::<f64>()
        })
        .collect();
    Signal { name: "test".into(), units: "mAU".into(), start_min: 0.0, step_min: 0.005, values }
}
fn exact(h: f64, w: f64) -> f64 {
    h * w * 60.0 * (2.0 * std::f64::consts::PI).sqrt()
}

#[test]
fn separate_gaussians_match_their_exact_area() {
    let want = [(6.0, 100.0, 0.1), (12.0, 10.0, 0.12), (20.0, 400.0, 0.15)];
    let got = integrate(&trace(&want, 0.02), &Settings::default());
    assert_eq!(got.len(), 3, "{got:#?}");
    for (p, (c, h, w)) in got.iter().zip(want) {
        assert!((p.retention_min - c).abs() < 0.01, "{p:?}");
        assert!((p.area / exact(h, w) - 1.0).abs() < 0.01, "{p:?} want {}", exact(h, w));
        assert!((p.width_half_min.unwrap() / (2.354_82 * w) - 1.0).abs() < 0.02, "{p:?}");
        assert_eq!(p.kind, "BB");
    }
}

#[test]
fn touching_peaks_share_a_baseline_and_keep_the_total() {
    let got = integrate(&trace(&[(10.0, 50.0, 0.1), (10.45, 50.0, 0.1)], 0.0), &Settings::default());
    assert_eq!(got.iter().map(|p| p.kind.as_str()).collect::<Vec<_>>(), ["BV", "VB"]);
    let total: f64 = got.iter().map(|p| p.area).sum();
    assert!((total / (2.0 * exact(50.0, 0.1)) - 1.0).abs() < 0.01, "{total}");
}

#[test]
fn a_blank_has_no_peaks() {
    assert!(integrate(&trace(&[], 0.05), &Settings::default()).is_empty());
}

#[test]
fn bad_files_are_refused() {
    assert!(matches!(chemstation::read_ch(b"hello"), Err(ReadError::NotThisFormat(_))));
    assert!(matches!(chemstation::read_ch(b"\x03130"), Err(ReadError::Damaged(_))));
    let mut b = vec![0u8; 8192];
    b[..4].copy_from_slice(b"\x03130");
    assert!(matches!(chemstation::read_ch(&b), Err(ReadError::Damaged(_))));
}
