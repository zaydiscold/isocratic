//! Runs with known answers for the cases that peak finders usually get wrong.
use isocratic_core::{fit::Curve, integrate::*, model::Signal};

/// A run of `minutes` at 5 points a second with noise of `sigma`, plus whatever `f` adds.
fn run(minutes: f64, sigma: f64, f: impl Fn(f64) -> f64) -> Signal {
    let mut r = 11u64;
    let mut wobble = || {
        // Twelve even numbers add up to something close to a bell curve.
        (0..12).map(|_| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (r >> 33) as f64 / (1u64 << 31) as f64 }).sum::<f64>() - 6.0
    };
    let values = (0..(minutes * 300.0) as usize).map(|i| f(i as f64 / 300.0) + sigma * wobble()).collect();
    Signal { name: "run".into(), units: "mAU".into(), start_min: 0.0, step_min: 1.0 / 300.0, values, ..Signal::default() }
}

/// Height `h` at time `c`, with a standard deviation of `s` minutes.
fn bell(t: f64, c: f64, h: f64, s: f64) -> f64 {
    h * (-0.5 * ((t - c) / s).powi(2)).exp()
}

fn area(h: f64, s: f64) -> f64 {
    h * s * 60.0 * (2.0 * std::f64::consts::PI).sqrt()
}

fn auto(sig: &Signal) -> Found {
    let set = Settings::default();
    complete(sig, &set, find(sig, &set), &[], None)
}

fn near(p: &Peak, want: f64, part: f64) {
    assert!((p.area / want - 1.0).abs() < part, "area {} at {:.3}, should be {want}: {p:?}", p.area, p.retention_min);
}

/// The peak at this time, or a panic that lists what there is.
fn at(f: &Found, t: f64) -> &Peak {
    f.peaks.iter().find(|p| (p.retention_min - t).abs() < 0.05).unwrap_or_else(|| panic!("nothing at {t}, only {:?}", f.peaks.iter().map(|p| p.retention_min).collect::<Vec<_>>()))
}

fn says(p: &Peak, what: &str) {
    assert!(p.warnings.iter().any(|w| w.contains(what)), "no word about \"{what}\": {p:?}");
}

#[test]
fn times_counted_from_long_ago_change_no_area() {
    let two = |from: f64| { let mut s = run(4.0, 0.001, |t| bell(t, 1.5, 1.0, 0.02) + bell(t, 1.5525, 1.0, 0.02)); s.start_min = from; auto(&s) };
    let (here, there) = (two(0.0), two(29_600_000.0));
    assert_eq!((here.peaks.len(), there.peaks.len()), (2, 2));
    for (a, b) in here.peaks.iter().zip(&there.peaks) {
        assert!((b.area / a.area - 1.0).abs() < 1e-3 && (b.retention_min - 29_600_000.0 - a.retention_min).abs() < 1e-6, "{} {}", a.area, b.area);
    }
}

#[test]
fn a_crowded_run_keeps_all_its_peaks() {
    for n in [3, 10, 20, 30] {
        let sig = run(20.0, 0.05, |t| (0..n).map(|k| bell(t, 1.0 + k as f64 * 18.0 / n as f64, 100.0, 0.05)).sum());
        let f = auto(&sig);
        assert_eq!(f.peaks.len(), n);
        f.peaks.iter().for_each(|p| near(p, area(100.0, 0.05), 0.02));
    }
}

#[test]
fn the_length_of_the_run_and_the_window_do_not_matter() {
    let peak = |t: f64| bell(t, 3.0, 50.0, 0.05) + bell(t, 4.0, 5.0, 0.05);
    for minutes in [6.0, 20.0, 60.0] {
        let f = auto(&run(minutes, 0.05, peak));
        assert_eq!(f.peaks.len(), 2, "{minutes} minutes");
        near(at(&f, 4.0), area(5.0, 0.05), 0.04);
    }
    let sig = run(60.0, 0.05, peak);
    let set = Settings { from_min: Some(2.0), to_min: Some(5.0), ..Settings::default() };
    let p = &find(&sig, &set).peaks;
    assert_eq!(p.len(), 2);
    near(&p[0], area(50.0, 0.05), 0.01);
}

/// Under a constant solvent the plate count is the same for all peaks, so late ones are broad.
#[test]
fn late_broad_peaks_are_found_beside_early_narrow_ones() {
    let times = [1.0, 1.4, 2.1, 3.2, 5.0, 8.0, 12.0, 18.0];
    let sigma = |t: f64| t / 100.0;
    let sig = run(22.0, 0.05, |t| times.iter().map(|c| bell(t, *c, 40.0 / c, sigma(*c))).sum());
    let f = auto(&sig);
    assert_eq!(f.peaks.len(), times.len(), "{:?}", f.peaks.iter().map(|p| p.retention_min).collect::<Vec<_>>());
    assert!(f.widening > 0.01 && f.peak_width_min < 0.04, "{} {}", f.widening, f.peak_width_min);
    for (p, c) in f.peaks.iter().zip(times) {
        near(p, area(40.0 / c, sigma(c)), 0.04);
    }
}

#[test]
fn a_solvent_gradient_does_not_count_as_a_peak() {
    let sig = run(30.0, 0.03, |t| 40.0 / (1.0 + (-(t - 18.0) / 3.0).exp()) + 6.0 * (-0.5 * ((t - 9.0) / 3.0f64).powi(2)).exp() + (1..14).map(|k| bell(t, 2.0 * k as f64, 8.0, 0.06)).sum::<f64>());
    let f = auto(&sig);
    assert_eq!(f.peaks.len(), 13);
    f.peaks.iter().for_each(|p| near(p, area(8.0, 0.06), 0.05));
}

#[test]
fn a_small_peak_on_a_long_tail_is_seen() {
    let big = Curve { area: 25.0, centre: 5.0, sigma: 0.05, tau: 0.2 };
    let small = Curve { area: 0.25, centre: 5.8, sigma: 0.04, tau: 0.01 };
    let f = auto(&run(12.0, 0.02, |t| big.at(t) + small.at(t)));
    let p = at(&f, 5.8);
    assert!(p.kind == "Fit" || !p.warnings.is_empty(), "{p:?}");
    near(p, small.area * 60.0, 0.1);
}

#[test]
fn a_peak_on_a_hump_does_not_take_the_hump() {
    let f = auto(&run(6.0, 0.02, |t| bell(t, 3.0, 20.0, 0.6) + bell(t, 3.2, 50.0, 0.04)));
    near(at(&f, 3.2), area(50.0, 0.04), 0.05);
}

#[test]
fn a_dip_does_not_drag_the_baseline_down() {
    let f = auto(&run(12.0, 0.03, |t| bell(t, 5.0, 30.0, 0.05) - bell(t, 4.8, 20.0, 0.03)));
    let p = at(&f, 5.0);
    assert!(p.baseline[0].abs() < 1.0 && p.baseline[1].abs() < 1.0, "{p:?}");
}

#[test]
fn a_shoulder_is_brought_out_or_named() {
    let (a, b) = (Curve { area: 5.0, centre: 5.0, sigma: 0.05, tau: 0.005 }, Curve { area: 1.5, centre: 5.13, sigma: 0.05, tau: 0.005 });
    let sig = run(12.0, 0.03, |t| a.at(t) + b.at(t));
    let f = auto(&sig);
    near(at(&f, 5.13), b.area * 60.0, 0.1);
    let set = Settings { overlap: Overlap::Drop, ..Settings::default() };
    let cut = complete(&sig, &set, find(&sig, &set), &[], None);
    assert_eq!(cut.peaks.len(), 1);
    says(&cut.peaks[0], "shoulder");
}

#[test]
fn what_cannot_be_measured_is_said() {
    // The detector stops at 60.
    let f = auto(&run(12.0, 0.03, |t| bell(t, 5.0, 100.0, 0.08).min(60.0)));
    says(at(&f, 5.0), "Flat top");
    // The run ends on a peak, and another starts on one.
    let f = auto(&run(6.0, 0.03, |t| bell(t, 5.96, 50.0, 0.05)));
    says(at(&f, 5.96), "Cut off");
    let f = auto(&run(6.0, 0.03, |t| bell(t, 0.0, 50.0, 0.05) + bell(t, 3.0, 50.0, 0.05)));
    assert_eq!(f.peaks.len(), 1);
    // A window that cuts through a peak.
    let sig = run(12.0, 0.03, |t| bell(t, 5.0, 50.0, 0.08));
    let set = Settings { to_min: Some(5.05), ..Settings::default() };
    says(&complete(&sig, &set, find(&sig, &set), &[], None).peaks[0], "Cut off");
}

#[test]
fn a_large_peak_after_a_drifting_start_is_kept() {
    let f = auto(&run(20.0, 0.02, |t| 0.6 * t + bell(t, 1.5, 33.0, 0.035)));
    near(at(&f, 1.5), area(33.0, 0.035), 0.02);
}

/// Real noise is not independent from point to point. Its slow part must not become peaks.
#[test]
fn slow_noise_makes_no_peaks() {
    for seed in 1..=8u64 {
        let mut r = seed;
        let mut v = 0.0;
        let values = (0..9000).map(|_| {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            v = 0.97 * v + (r >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
            v
        }).collect();
        let f = auto(&Signal { name: "blank".into(), units: "mAU".into(), start_min: 0.0, step_min: 1.0 / 300.0, values, ..Signal::default() });
        assert!(f.peaks.is_empty(), "seed {seed}: {:?}", f.peaks);
    }
}

/// A baseline that wanders far more than the detector rustles is full of bumps. They are not peaks,
/// and whoever wants them can have them.
#[test]
fn bumps_of_a_wandering_baseline_are_left_out() {
    let mut r = 5u64;
    let (mut v, mut w) = (0.0, 0.0);
    let wander: Vec<f64> = (0..9000).map(|_| {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        v = 0.98 * v + (r >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
        w = 0.98 * w + 0.02 * v;
        w
    }).collect();
    let mut sig = run(30.0, 0.004, |t| bell(t, 12.0, 60.0, 0.06) + bell(t, 20.0, 25.0, 0.08));
    sig.values.iter_mut().zip(&wander).for_each(|(y, w)| *y += 0.15 * w);
    let f = auto(&sig);
    near(at(&f, 12.0), area(60.0, 0.06), 0.03);
    near(at(&f, 20.0), area(25.0, 0.08), 0.05);
    let all = complete(&sig, &Settings { min_height: Some(0.05), ..Settings::default() }, find(&sig, &Settings { min_height: Some(0.05), ..Settings::default() }), &[], None);
    assert!(all.peaks.len() >= 20 && 3 * f.peaks.len() <= all.peaks.len(), "{} peaks with everything, {} by itself", all.peaks.len(), f.peaks.len());
    assert!(f.notes.iter().any(|n| n.contains("less than 3 times above the noise and were left out")), "{:?}", f.notes);
}

/// The steadiness check measures with a narrower width. A wide peak must not vanish there.
#[test]
fn a_width_set_far_too_narrow_still_finds_the_wide_peak() {
    let sig = run(40.0, 0.01, |t| bell(t, 5.0, 3.0, 0.02) + bell(t, 20.0, 1000.0, 0.45));
    for width in [0.015, 0.02, 0.025, 0.03, 0.05, 0.08, 0.2] {
        let set = Settings { peak_width_min: Some(width), ..Settings::default() };
        let f = complete(&sig, &set, find(&sig, &set), &[], None);
        near(at(&f, 20.0), area(1000.0, 0.45), 0.02);
        assert!(!f.notes.iter().any(|n| n.contains("not in any peak")), "{width}: {:?}", f.notes);
    }
}

#[test]
fn adding_a_constant_or_scaling_changes_nothing_else() {
    let sig = run(12.0, 0.03, |t| 0.1 * t + bell(t, 3.0, 40.0, 0.05) + bell(t, 3.2, 20.0, 0.05) + bell(t, 8.0, 9.0, 0.07));
    let plain = auto(&sig);
    for (plus, times) in [(1000.0, 1.0), (0.0, 1000.0), (-50.0, 0.001)] {
        let other = auto(&Signal { values: sig.values.iter().map(|v| (v + plus) * times).collect(), ..sig.clone() });
        assert_eq!(plain.peaks.len(), other.peaks.len());
        for (a, b) in plain.peaks.iter().zip(&other.peaks) {
            assert!((b.area / times / a.area - 1.0).abs() < 1e-3, "{a:?} {b:?}");
        }
    }
}

/// A solvent step climbs far more than the peaks on it, and never comes down.
#[test]
fn a_steep_rise_is_not_a_peak() {
    for (rise, wide) in [(40.0, 1.5), (100.0, 0.8), (40.0, 0.4), (-30.0, 0.8)] {
        let climb = |t: f64| rise / (1.0 + (-(t - 10.0) / wide).exp());
        let f = auto(&run(20.0, 0.02, |t| climb(t) + bell(t, 4.0, 20.0, 0.1) + bell(t, 16.5, 20.0, 0.1)));
        assert_eq!(f.peaks.len(), 2, "rise {rise} over {wide}: {:?}", f.peaks.iter().map(|p| (p.retention_min, p.height)).collect::<Vec<_>>());
        f.peaks.iter().for_each(|p| near(p, area(20.0, 0.1), 0.05));
    }
    // On the rise itself.
    let f = auto(&run(20.0, 0.02, |t| 40.0 / (1.0 + (-(t - 10.0) / 1.5).exp()) + bell(t, 9.0, 20.0, 0.1)));
    assert_eq!(f.peaks.len(), 1);
    assert!((f.peaks[0].area / area(20.0, 0.1) - 1.0).abs() < 0.05 || !f.peaks[0].warnings.is_empty(), "{:?}", f.peaks[0]);
}

/// Gas chromatography: the front climbs from the ground to the top within a few points, while other
/// peaks in the same run are many times wider. Smoothing meant for those must not round the front off.
#[test]
fn a_front_of_a_few_points_keeps_its_foot_and_its_top() {
    let c = Curve { area: 1.0, centre: 2.5, sigma: 0.0035, tau: 0.012 };
    let top = (0..4000).map(|i| c.at(2.4 + i as f64 * 1e-4)).fold(0.0, f64::max);
    let sharp = |t: f64| 47_000.0 * c.at(t) / top;
    let true_area = (0..400_000).map(|i| sharp(2.4 + i as f64 * 1e-5)).sum::<f64>() * 1e-5 * 60.0;
    let sig = run(14.0, 0.05, |t| 4.0 + sharp(t) + (0..6).map(|k| bell(t, 5.0 + 1.4 * k as f64, 900.0, 0.05)).sum::<f64>());
    let f = auto(&sig);
    assert_eq!(f.peaks.len(), 7);
    let p = at(&f, 2.5);
    near(p, true_area, 0.01);
    assert!(p.baseline[0].abs() < 8.0, "the baseline starts partway up the front: {p:?}");
    let highest = sig.values.iter().cloned().fold(0.0, f64::max);
    assert!((p.height / (highest - 4.0) - 1.0).abs() < 0.03, "{} and {highest}", p.height);
}

/// Two peaks that hardly part share the ground on both sides, however narrow the search was.
#[test]
fn no_baseline_climbs_the_side_of_a_peak() {
    let sig = run(12.0, 0.05, |t| bell(t, 5.0, 3000.0, 0.04) + bell(t, 5.13, 1400.0, 0.02) + bell(t, 5.3, 2000.0, 0.04) + bell(t, 9.0, 500.0, 0.05));
    for width in [0.02, 0.03, 0.05, 0.08] {
        let set = Settings { peak_width_min: Some(width), widening: Some(0.0), overlap: Overlap::Drop, ..Settings::default() };
        let f = complete(&sig, &set, find(&sig, &set), &[], None);
        for p in f.peaks.iter().filter(|p| p.height > 100.0) {
            assert!(p.baseline.iter().all(|b| b.abs() < 0.02 * 3000.0), "width {width}: {:.3} {:?}", p.retention_min, p.baseline);
        }
    }
}

#[test]
fn a_run_with_nothing_in_it_has_no_peaks() {
    // Steady climbs and falls, a bend, column bleed. The width is given or measured.
    let shapes: [fn(f64) -> f64; 5] = [|_| 0.0, |t| 0.06 * t, |t| -0.2 * t, |t| 3.0 / (1.0 + (-(t - 9.0)).exp()), |t| 0.8 * (0.3 * (t - 20.0)).exp()];
    for (k, f) in shapes.into_iter().enumerate() {
        for width in [None, Some(0.06), Some(0.126), Some(0.4)] {
            let (sig, set) = (run(20.0, 0.012, f), Settings { peak_width_min: width, ..Settings::default() });
            let found = complete(&sig, &set, find(&sig, &set), &[], None);
            assert!(found.peaks.is_empty(), "shape {k}, width {width:?}: {:?}", found.peaks);
        }
    }
}

#[test]
fn a_peak_cut_off_by_the_end_of_the_run_is_marked_or_left_out_aloud() {
    // The end comes this many standard deviations after the top.
    for (after, height) in [(-0.5, 2.0), (0.0, 2.0), (0.3, 2.0), (0.3, 20.0), (0.6, 20.0), (1.0, 2.0), (1.0, 20.0), (2.0, 2.0)] {
        let f = auto(&run(10.0 + after * 0.05, 0.02, |t| 0.1 * t + bell(t, 4.0, 5.0, 0.05) + bell(t, 10.0, height, 0.05)));
        match f.peaks.iter().find(|p| p.retention_min > 9.0) {
            Some(p) => says(p, "Cut off"),
            None => assert!(f.notes.iter().any(|n| n.contains("cut off and was left out")), "{after} {height}: not a word, {:?}", f.notes),
        }
        assert_eq!(f.peaks.iter().filter(|p| p.retention_min < 9.0).count(), 1);
    }
}

#[test]
fn a_hump_as_long_as_the_gradient_is_doubted() {
    // The solvent climbs for ten minutes and comes back within one. The peak on it is seconds wide.
    let ramp = |t: f64| { let u = ((t - 6.0) / 11.0).clamp(0.0, 1.0); let q = ((t - 17.5) / 0.8).clamp(0.0, 1.0); 40.0 * u * u * (3.0 - 2.0 * u) * (1.0 - q * q * (3.0 - 2.0 * q)) };
    let f = auto(&run(20.0, 0.02, |t| ramp(t) + bell(t, 3.0, 20.0, 0.05)));
    near(at(&f, 3.0), area(20.0, 0.05), 0.02);
    assert!(at(&f, 3.0).warnings.is_empty());
    f.peaks.iter().filter(|p| p.retention_min > 5.0).for_each(|p| says(p, "Far wider than the other peaks"));
    // A broad main peak among specks is a main peak.
    let f = auto(&run(20.0, 0.02, |t| bell(t, 10.0, 200.0, 0.6) + (1..8).map(|k| bell(t, k as f64 * 0.9, 1.0, 0.02)).sum::<f64>()));
    assert!(at(&f, 10.0).warnings.is_empty(), "{:?}", at(&f, 10.0));
}

#[test]
fn small_peaks_beside_a_giant_solvent_are_kept() {
    // Counts from a GC detector: the solvent is a million times the noise.
    let sig = run(30.0, 30.0, |t| bell(t, 2.0, 4e8, 0.05) + bell(t, 9.0, 2e4, 0.05) + bell(t, 15.0, 1e3, 0.05) + bell(t, 22.0, 5e5, 0.06));
    let f = auto(&sig);
    assert_eq!(f.peaks.len(), 4, "{:?}", f.peaks.iter().map(|p| p.retention_min).collect::<Vec<_>>());
    near(at(&f, 9.0), area(2e4, 0.05), 0.02);
    near(at(&f, 15.0), area(1e3, 0.05), 0.06);
}

#[test]
fn whole_numbers_are_a_kind_of_noise() {
    // Less than one step of real noise, so most neighbours are equal.
    let mut sig = run(20.0, 0.35, |t| bell(t, 4.0, 300.0, 0.05) + bell(t, 12.0, 40.0, 0.05));
    sig.values.iter_mut().for_each(|v| *v = v.round());
    let f = auto(&sig);
    assert_eq!(f.peaks.len(), 2, "{:?}", f.peaks);
    near(at(&f, 4.0), area(300.0, 0.05), 0.02);
    // With no noise at all the peaks are stairs, and that is worth a word.
    let mut sig = run(20.0, 0.0, |t| bell(t, 4.0, 300.0, 0.05) + bell(t, 12.0, 10.0, 0.05));
    sig.values.iter_mut().for_each(|v| *v = v.round());
    assert!(auto(&sig).notes.iter().any(|n| n.contains("in steps of 1")));
}

#[test]
fn a_peak_without_a_top_of_its_own_is_measured_or_named() {
    // Resolution 0.7 to 0.8. The trace has one top and a bend.
    for (gap, share) in [(0.16, 0.1), (0.16, 0.2), (-0.16, 0.2), (0.18, 0.05), (-0.18, 0.05)] {
        let (a, b) = (Curve { area: 20.0, centre: 5.0, sigma: 0.05, tau: 0.02 }, Curve { area: 20.0 * share, centre: 5.0 + gap, sigma: 0.05, tau: 0.02 });
        let f = auto(&run(12.0, 0.02, |t| a.at(t) + b.at(t)));
        match f.peaks.len() {
            1 => says(&f.peaks[0], "shoulder"),
            n => {
                assert_eq!(n, 2);
                near(&f.peaks[(gap < 0.0) as usize], a.area * 60.0, 0.02);
                near(&f.peaks[(gap > 0.0) as usize], b.area * 60.0, 0.15);
            }
        }
    }
}

#[test]
fn a_slow_tail_is_not_a_second_peak() {
    for (part, tau) in [(0.05, 0.1), (0.1, 0.2), (0.2, 0.2), (0.2, 0.4)] {
        let (a, b) = (Curve { area: 20.0 * (1.0 - part), centre: 5.0, sigma: 0.05, tau: 0.02 }, Curve { area: 20.0 * part, centre: 5.0, sigma: 0.05, tau });
        let f = auto(&run(14.0, 0.02, |t| a.at(t) + b.at(t)));
        assert_eq!(f.peaks.len(), 1, "{part} {tau}: {:?}", f.peaks);
        near(&f.peaks[0], 1200.0, 0.02);
    }
}

#[test]
fn curves_that_do_not_suit_the_peaks_are_doubted() {
    // Both peaks start slowly and end fast. The curves can only do the reverse.
    let lean = |t: f64, c: f64, h: f64| bell(t, c, h, if t < c { 0.07 } else { 0.05 });
    let f = auto(&run(12.0, 0.02, |t| lean(t, 5.0, 100.0) + lean(t, 5.17, 60.0)));
    assert!(f.peaks.iter().all(|p| !p.warnings.is_empty()), "{:?}", f.peaks);
}

#[test]
fn a_late_hump_thirty_times_wider_is_a_peak_or_gets_a_note() {
    let f = auto(&run(40.0, 0.02, |t| (1..12).map(|k| bell(t, k as f64 * 1.5, 40.0, 0.04)).sum::<f64>() + bell(t, 31.0, 30.0, 1.2)));
    let seen = f.peaks.iter().any(|p| (p.retention_min - 31.0).abs() < 1.0) || f.notes.iter().any(|n| n.contains("not in any peak"));
    assert!(seen, "{:?}", f.notes);
}

#[test]
fn a_run_in_millilitres_is_never_told_about_minutes() {
    use isocratic_core::integrate::{complete, find, Edit, Settings};
    // A shoulder, hand edits that work and one that does not.
    let values: Vec<f64> = (0..4000).map(|i| { let x = i as f64 * 0.005; let bell = |c: f64, h: f64, w: f64| h * (-0.5 * ((x - c) / w).powi(2)).exp(); bell(8.0, 100.0, 0.1) + bell(8.27, 12.0, 0.1) + bell(14.0, 60.0, 0.1) + 0.02 * ((i * 7919 % 101) as f64 / 101.0 - 0.5) }).collect();
    let sig = isocratic_core::model::Signal { values, step_min: 0.005, axis: Some("ml".into()), ..Default::default() };
    let set = Settings { overlap: isocratic_core::integrate::Overlap::Drop, ..Default::default() };
    let edits = [Edit::Set { start_min: 13.95, end_min: 14.6 }, Edit::Split { at_min: 8.1 }, Edit::Remove { start_min: 1.0, end_min: 2.0 }];
    let found = complete(&sig, &set, find(&sig, &set), &edits, None);
    let words: Vec<String> = found.notes.iter().chain(found.done.iter().map(|d| &d.text)).chain(found.peaks.iter().flat_map(|p| &p.warnings)).cloned().collect();
    assert!(words.iter().any(|w| w.contains(" ml")), "{words:?}");
    assert!(!words.iter().any(|w| w.contains(" min ") || w.ends_with(" min")), "{words:?}");
}

#[test]
fn one_absurd_point_changes_no_result() {
    let bell = |c: f64, h: f64, t: f64| h * (-0.5 * ((t - c) / 0.05).powi(2)).exp();
    let clean = run(10.0, 0.02, |t| bell(4.0, 100.0, t) + bell(6.0, 30.0, t));
    let set = Settings::default();
    let want = analyse(&clean, &set, &[], None);
    assert_eq!(want.len(), 2);
    // On quiet ground, below it, on top of a peak, on its side, at both ends.
    for (at, value) in [(2250, 1e308), (2250, 1000.0), (2250, -1000.0), (1200, 1e6), (1190, 1e4), (0, 1e308), (2999, 1e9)] {
        let mut sig = clean.clone();
        sig.values[at] = value;
        let found = complete(&sig, &set, find(&sig, &set), &[], None);
        assert_eq!(found.peaks.len(), 2, "{value} at {at}: {:?}", found.peaks.iter().map(|p| p.retention_min).collect::<Vec<_>>());
        for (p, q) in found.peaks.iter().zip(&want) {
            assert!((p.area / q.area - 1.0).abs() < 1e-3 && (p.area_percent - q.area_percent).abs() < 0.1 && p.warnings == q.warnings, "{value} at {at}: {} and {} {:?}", p.area, q.area, p.warnings);
        }
        assert!(found.notes.iter().any(|n| n.contains("One reading at")), "{value} at {at}: {:?}", found.notes);
        assert_eq!(sig.values[at], value, "the trace is left as it was read");
    }
}

#[test]
fn a_peak_of_two_points_is_no_stray() {
    // Hardly two points wide at half height, and tall.
    let sig = run(10.0, 0.02, |t| 500.0 * (-0.5 * ((t - 5.0) / 0.003).powi(2)).exp() + 100.0 * (-0.5 * ((t - 2.0) / 0.05).powi(2)).exp());
    let found = find(&sig, &Settings::default());
    assert!(!found.notes.iter().any(|n| n.contains("One reading at")), "{:?}", found.notes);
}

/// The main peak tails so badly that it is far wider than the small one riding on it.
#[test]
fn a_rider_on_a_bad_tail_gets_its_own_area() {
    let (big, small) = (Curve { area: 1000.0, centre: 5.0, sigma: 0.06, tau: 0.15 }, Curve { area: 8.0, centre: 5.55, sigma: 0.05, tau: 0.003 });
    let f = auto(&run(12.0, 0.05, |t| big.at(t) + small.at(t)));
    near(at(&f, 5.55), small.area * 60.0, 0.05);
    near(at(&f, big.top().0), big.area * 60.0, 0.001);
    // Alone, the same tail is one peak.
    assert_eq!(auto(&run(12.0, 0.05, |t| big.at(t))).peaks.len(), 1);
}

#[test]
fn one_stray_reading_changes_nothing_and_is_named() {
    let clean = run(8.0, 0.2, |t| bell(t, 4.0, 1000.0, 0.05));
    for (i, v) in [(600, 1e308), (600, 5000.0), (600, -5000.0), (1206, 9000.0), (1206, -1000.0)] {
        let mut sig = clean.clone();
        sig.values[i] = v;
        let f = auto(&sig);
        assert_eq!(f.peaks.len(), 1, "{v} at {i}");
        near(&f.peaks[0], area(1000.0, 0.05), 0.005);
        assert!(f.notes.iter().any(|n| n.starts_with("One reading at")), "{v} at {i}: {:?}", f.notes);
    }
    assert!(auto(&clean).notes.is_empty());
}

/// Four points across at half height is little, but it is a peak.
#[test]
fn a_very_sharp_peak_is_not_a_stray_reading() {
    for points in [0.6, 0.8, 1.2, 1.7] {
        let sig = run(8.0, 0.2, |t| bell(t, 4.0, 1000.0, points / 300.0) + bell(t, 6.0, 500.0, 0.05));
        let f = auto(&sig);
        assert!(f.notes.iter().all(|n| !n.starts_with("One reading")), "{points}: {:?}", f.notes);
        at(&f, 4.0);
    }
}

#[test]
fn a_stray_reading_is_named_in_full_and_only_inside_the_chosen_window() {
    let mut sig = run(8.0, 0.2, |t| bell(t, 4.0, 1000.0, 0.05));
    sig.values[600] = -1598976.0;
    let notes = |from, to| find(&sig, &Settings { from_min: from, to_min: to, ..Settings::default() }).notes;
    let says = |n: Vec<String>| n.iter().any(|n| n.starts_with("One reading at 2.000 min is -1598976,"));
    assert!(says(notes(None, None)) && says(notes(Some(1.0), Some(6.0))));
    assert!(notes(Some(3.0), Some(6.0)).is_empty());
}

/// A shifted log-normal, the tail of real columns: it dies away ever more slowly.
fn tailed(t: f64, area: f64, c: f64, s: f64, k: f64) -> f64 {
    let u = 1.0 + k * (t - c) / s + (k * k / 2.0).exp_m1();
    if u <= 0.0 { 0.0 } else { area / s / (2.0 * std::f64::consts::PI).sqrt() / u * (-0.5 * (u.ln() / k).powi(2)).exp() }
}

/// Peaks D2 and D3 of Enmark and others, J. Pharm. Biomed. Anal. 2026, 10.1016/j.jpba.2026.117740. A
/// cut at the valley makes the small one 3.5 times too large.
#[test]
fn a_small_peak_on_a_tail_is_measured_from_the_tail() {
    let sig = run(6.0, 0.13, |t| 1000.0 * tailed(t, 1.2, 2.0, 0.15, 0.6) + bell(t, 3.0, 15.96, 0.05));
    let f = auto(&sig);
    assert_eq!(f.peaks.len(), 2, "{:?}", f.peaks);
    near(at(&f, 3.0), area(15.96, 0.05), 0.03);
    near(&f.peaks[0], 1000.0 * 1.2 * 60.0, 0.005);
    assert_eq!(at(&f, 3.0).kind, "TT");
    assert!(f.notes.iter().any(|n| n.contains("rides on the tail of a larger one")), "{:?}", f.notes);
    // What the small one has and what the large one has is all there is, and nothing twice.
    assert_eq!(f.peaks[0].riders, at(&f, 3.0).area);
    let all: f64 = sig.values.iter().sum::<f64>() * sig.step_min * 60.0;
    assert!(((f.peaks[0].area + at(&f, 3.0).area) / all - 1.0).abs() < 0.005);
    // Whoever wants the cut can have it.
    let drop = Settings { overlap: Overlap::Drop, ..Settings::default() };
    let cut = complete(&sig, &drop, find(&sig, &drop), &[], None);
    assert!(at(&cut, 3.0).area > 2.5 * area(15.96, 0.05), "{:?}", cut.peaks);
}

/// Chromatogram F of the same paper: five needles in a row on one tail, down to a fiftieth of a
/// percent of the large peak. Two programs that labs pay for are off by up to 700% there.
#[test]
fn a_row_of_needles_on_one_tail() {
    let needles = [(2.3, 40.0, 0.01), (2.4, 20.0, 0.01), (2.5, 4.0, 0.006), (2.6, 30.0, 0.01), (2.7, 4.0, 0.006)];
    // Twenty points a second, as in the paper.
    let fine = Signal { step_min: 1.0 / 1200.0, values: { let noise = run(24.0, 0.81, |_| 0.0).values; (0..7200).map(|i| { let t = i as f64 / 1200.0; noise[i] + 1000.0 * tailed(t, 1.91, 2.0, 0.15, 0.6) + needles.iter().map(|&(c, a, s)| bell(t, c, a / s / (2.0 * std::f64::consts::PI).sqrt(), s)).sum::<f64>() }).collect() }, ..run(1.0, 0.0, |_| 0.0) };
    let f = auto(&fine);
    assert_eq!(f.peaks.len(), 6, "{:?}", f.peaks.iter().map(|p| p.retention_min).collect::<Vec<_>>());
    for (c, a, _) in needles {
        near(f.peaks.iter().find(|p| (p.retention_min - c).abs() < 0.01).unwrap(), a * 60.0, 0.06);
    }
    near(&f.peaks[0], 1910.0 * 60.0, 0.01);
}

/// Refractive index and indirect UV give dips. They are named, and counted when the method says so.
/// Next to one, no ghost comes up out of it, and the real peak starts on the ground.
#[test]
fn a_dip_is_named_or_counted_and_leaves_no_ghost() {
    let sig = run(12.0, 0.02, |t| 100.0 + bell(t, 3.0, 50.0, 0.06) - bell(t, 6.0, 30.0, 0.06) + bell(t, 6.4, 40.0, 0.06) - bell(t, 9.0, 8.0, 0.06));
    let f = auto(&sig);
    assert_eq!(f.peaks.len(), 2, "{:?}", f.peaks);
    near(at(&f, 3.0), area(50.0, 0.06), 0.01);
    near(at(&f, 6.4), area(40.0, 0.06), 0.02);
    assert!(f.notes.iter().any(|n| n.contains("Dips below the baseline at 6.00 and 9.00 min")), "{:?}", f.notes);
    let set = Settings { dips: true, ..Settings::default() };
    let f = complete(&sig, &set, find(&sig, &set), &[], None);
    assert_eq!(f.peaks.iter().map(|p| p.dip).collect::<Vec<_>>(), [false, true, false, true]);
    for (t, h) in [(3.0, 50.0), (6.0, 30.0), (6.4, 40.0), (9.0, 8.0)] {
        near(at(&f, t), area(h, 0.06), 0.02);
    }
}

/// A valley between two tall peaks is no dip, and what the setting does not concern stays as it was.
#[test]
fn counting_dips_changes_no_peak_that_goes_up() {
    let sig = run(20.0, 0.02, |t| 5.0 + 0.1 * t + bell(t, 8.0, 80.0, 0.2) + bell(t, 9.4, 117.0, 0.2) + bell(t, 14.0, 5.0, 0.12));
    let (plain, set) = (auto(&sig), Settings { dips: true, ..Settings::default() });
    let f = complete(&sig, &set, find(&sig, &set), &[], None);
    assert_eq!(plain.peaks.len(), 3);
    assert_eq!(f.peaks.len(), 3, "{:?}", f.peaks);
    assert!(f.peaks.iter().zip(&plain.peaks).all(|(p, q)| !p.dip && (p.area / q.area - 1.0).abs() < 1e-6));
}

/// Two forms that turn into each other on the column leave a level bridge between their peaks.
#[test]
fn a_plateau_between_two_peaks_is_shared_and_named() {
    let bridge = |t: f64| 8.0 / (1.0 + ((5.0 - t) / 0.03).exp()) / (1.0 + ((t - 6.0) / 0.03).exp());
    let f = auto(&run(12.0, 0.02, |t| bell(t, 5.0, 100.0, 0.06) + bell(t, 6.0, 80.0, 0.06) + bridge(t)));
    assert_eq!(f.peaks.len(), 2, "{:?}", f.peaks);
    let all = area(100.0, 0.06) + area(80.0, 0.06) + 8.0 * 60.0;
    assert!(((f.peaks[0].area + f.peaks[1].area) / all - 1.0).abs() < 0.02, "{:?}", f.peaks);
    f.peaks.iter().for_each(|p| says(p, "Two forms that turn into each other"));
}

/// A room that warms and cools sways the baseline by more than a small peak is high.
#[test]
fn a_slow_wave_is_no_row_of_peaks() {
    let wave = |t: f64| 4.0 * (t * std::f64::consts::TAU / 6.0).sin();
    let f = auto(&run(40.0, 0.02, |t| 10.0 + wave(t) + bell(t, 11.0, 30.0, 0.08) + bell(t, 21.0, 6.0, 0.08) + bell(t, 31.0, 90.0, 0.08)));
    assert_eq!(f.peaks.len(), 3, "{:?}", f.peaks.iter().map(|p| (p.retention_min, p.area)).collect::<Vec<_>>());
    for (t, h) in [(11.0, 30.0), (21.0, 6.0), (31.0, 90.0)] {
        near(at(&f, t), area(h, 0.08), 0.05);
    }
    assert!(f.notes.iter().any(|n| n.contains("a room") || n.contains("A room")), "{:?}", f.notes);
}

/// The outline of a peak that carries others follows its tail below them, and comes back along the
/// baseline, so that what is coloured in is what is counted.
#[test]
fn what_is_drawn_of_a_carrying_peak_is_what_is_counted() {
    let sig = run(6.0, 0.13, |t| 1000.0 * tailed(t, 1.2, 2.0, 0.15, 0.6) + bell(t, 3.0, 15.96, 0.05));
    let f = auto(&sig);
    let line = f.peaks[0].outline.as_ref().unwrap();
    let twice: f64 = line.iter().zip(line.iter().cycle().skip(1)).map(|(a, b)| (b[0] - a[0]) * (a[1] + b[1])).sum();
    near(&f.peaks[0], twice / 2.0 * 60.0, 0.002);
}

/// A detector whose limit lies low writes that limit many times in a row, however much noise there is.
#[test]
fn a_low_limit_under_noise_is_a_flat_top() {
    let mut sig = run(8.0, 0.08, |t| 10.0 + bell(t, 4.0, 40.0, 0.12));
    sig.values.iter_mut().for_each(|v| *v = v.min(12.0));
    let f = auto(&sig);
    assert_eq!(f.peaks.len(), 1);
    says(&f.peaks[0], "Flat top");
    // Noise on a peak that was not cut off is no limit.
    let f = auto(&run(8.0, 0.08, |t| 10.0 + bell(t, 4.0, 2.0, 0.12)));
    assert!(f.peaks[0].warnings.iter().all(|w| !w.contains("Flat top")), "{:?}", f.peaks);
}

/// A front that rises slower than drift does is left out of the area. Then that is said, with how
/// much lies there. Drift itself, and a hump that falls away on both sides, get no such word.
#[test]
fn a_front_too_slow_to_see_is_named() {
    let slow = |t: f64| if t < 20.0 { 60.0 * ((t - 20.0) / 1.2).exp() } else { 0.0 };
    let word = |f: &Found| f.peaks.iter().any(|p| p.warnings.iter().any(|w| w.contains("The trace keeps falling")));
    let f = auto(&run(30.0, 8.0, |t| 10.0 + bell(t, 20.0, 1000.0, 0.05) + slow(t)));
    assert!(word(&f), "{:?}", f.peaks);
    for sig in [run(30.0, 8.0, |t| 10.0 + 3.0 * t + bell(t, 20.0, 1000.0, 0.05)), run(30.0, 8.0, |t| 10.0 + bell(t, 20.0, 1000.0, 0.05) + bell(t, 20.0, 60.0, 3.0)), run(30.0, 8.0, |t| 10.0 + bell(t, 20.0, 1000.0, 0.05))] {
        let f = auto(&sig);
        assert!(!word(&f), "{:?}", f.peaks);
    }
}

/// A trace of nothing but zeros has nothing to say about where it ends.
#[test]
fn a_trace_of_zeros_is_not_high_at_its_end() {
    let f = auto(&run(8.0, 0.0, |_| 0.0));
    assert!(f.peaks.is_empty() && !f.notes.iter().any(|n| n.contains("still high")), "{:?}", f.notes);
}
