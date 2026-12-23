//! Files as instrument software writes them, made up here so that every number is known.
use isocratic_core::{engine::Engine, io::table::read_table};
use serde_json::json;

fn bell(t: f64) -> f64 {
    1000.0 * (-0.5 * ((t - 3.0) / 0.05f64).powi(2)).exp()
}

/// 1,800 points over six minutes.
fn rows(line: impl Fn(f64, f64) -> String) -> String {
    (0..1800).map(|i| i as f64 / 300.0).map(|t| line(t, bell(t))).collect()
}

fn highest(v: &[f64]) -> f64 {
    v.iter().cloned().fold(f64::MIN, f64::max)
}

#[test]
fn labsolutions_brings_its_peak_table_in_the_same_unit() {
    let text = format!("[Header]\nApplication Name\tLabSolutions\n\n[Peak Table(Detector A-Ch1)]\n# of Peaks\t1\nPeak#\tR.Time\tI.Time\tF.Time\tArea\tHeight\tMark\n1\t3.000\t2.80\t3.20\t7519884\t1000000\tMI\n\n[LC Chromatogram(Detector A-Ch1)]\nInterval(msec)\t200\nIntensity Units\tmV\nIntensity Multiplier\t0.001\nR.Time (min)\tIntensity\n{}", rows(|t, y| format!("{t:.5}\t{:.0}\n", y * 1000.0)));
    let t = read_table(text.as_bytes(), None).unwrap();
    assert_eq!((t.format, t.signals.len()), ("LabSolutions text", 1));
    let s = &t.signals[0];
    assert_eq!((s.name.as_str(), s.units.as_str()), ("Detector A-Ch1", "mV"));
    assert!((highest(&s.values) - 1000.0).abs() < 1e-6);
    assert_eq!(s.vendor.len(), 1);
    assert!((s.vendor[0].area - 7519.884).abs() < 1e-6 && s.vendor[0].kind == "MI");
}

#[test]
fn chromeleon_with_grouped_thousands_and_a_step_column() {
    let point = rows(|t, y| format!("{t:.6}\t0.2000\t{}\n", if y >= 1000.0 { "1,000.0000".into() } else { format!("{y:.4}") }));
    let text = format!("Injection Information:\t\nInjection Name\tTablet 3\nType\tUnknown\nDilution Factor\t10.0000\nRaw Data:\t\nTime (min)\tStep (s)\tValue (mAU)\n{point}");
    let t = read_table(text.as_bytes(), None).unwrap();
    assert_eq!((t.format, t.sample.as_str(), t.signals.len()), ("Chromeleon text", "Tablet 3", 1));
    assert_eq!(t.signals[0].units, "mAU");
    assert!((highest(&t.signals[0].values) - 1000.0).abs() < 0.1);
    assert_eq!((t.hints.role.as_deref(), t.hints.dilution), (Some("sample"), Some(10.0)));
}

#[test]
fn a_decimal_comma_is_not_a_separator() {
    let text = format!("Zeit;Signal\nmin;mAU\n{}", rows(|t, y| format!("{};{}\n", format!("{t:.5}").replace('.', ","), format!("{y:.3}").replace('.', ","))));
    let s = read_table(text.as_bytes(), None).unwrap().signals.remove(0);
    assert!((highest(&s.values) - 1000.0).abs() < 1e-6);
    assert!((s.step_min - 1.0 / 300.0).abs() < 1e-6);
}

#[test]
fn missing_rows_are_bridged_and_named() {
    let text = format!("Time (min),Signal (mAU)\n{}", rows(|t, y| if (4.0..4.2).contains(&t) { String::new() } else { format!("{t:.5},{y:.4}\n") }));
    let s = read_table(text.as_bytes(), None).unwrap().signals.remove(0);
    assert_eq!(s.values.len(), 1800);
    assert_eq!(s.gaps.len(), 1);
    assert!((s.gaps[0][0] - 4.0).abs() < 0.01 && (s.gaps[0][1] - 4.2).abs() < 0.01, "{:?}", s.gaps);
}

#[test]
fn a_peak_table_alone_is_refused_and_so_is_an_unclear_comma() {
    let table = "RT,Area\n1.2,100\n2.3,200\n3.1,50\n4.4,70\n5.0,80\n5.5,10\n6.0,3\n6.6,9\n7.0,1\n7.7,2\n8.0,3\n8.5,5\n";
    assert!(read_table(table.as_bytes(), None).is_err_and(|e| e.to_string().contains("too few")));
    // "1,234" with nothing to tell a thousand from a little over one.
    let text = format!("Time\tSignal\n{}", (0..200).map(|i| format!("{i}\t{},{:03}\n", 1 + i % 9, 100 + i)).collect::<String>());
    assert!(read_table(text.as_bytes(), None).is_err_and(|e| e.to_string().contains("could mean")));
}

#[test]
fn minutes_or_seconds_are_a_guess_that_is_said_and_can_be_changed() {
    let text = format!("Time,Signal\n{}", rows(|t, y| format!("{:.2},{y:.4}\n", t * 60.0)));
    let guess = read_table(text.as_bytes(), None).unwrap();
    assert!(guess.notes.iter().any(|n| n.contains("minutes or seconds")), "{:?}", guess.notes);
    let told = read_table(text.as_bytes(), Some("s")).unwrap();
    assert!(told.notes.is_empty());
    assert!((told.signals[0].step_min - 1.0 / 300.0).abs() < 1e-6);
}

/// The same run with the tables ChemStation leaves beside it, as text and as XML.
#[test]
fn chemstation_reports_find_their_own_signal() {
    let csv = format!("Time (min),\"DAD1 A, Sig=254,4 (mAU)\",\"DAD1 B, Sig=280,4 (mAU)\"\n{}", rows(|t, y| format!("{t:.5},{y:.4},{:.4}\n", y / 2.0)));
    let text = "Signal 1: DAD1 A, Sig=254,4 Ref=off\r\n\r\nPeak RetTime Type  Width     Area      Height     Area  \r\n  #   [min]        [min]   [mAU*s]     [mAU]        %\r\n----|-------|----|-------|----------|----------|--------|\r\n   1   3.000 BV R  0.1177 7519.88400 1000.00000 100.0000\r\n\r\nSignal 2: DAD1 B, Sig=280,4 Ref=off\r\n\r\n   1   3.000 BB    0.1177 3759.94200  500.00000 100.0000\r\n";
    let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let peak = |a: f64| format!("<IntegrationResults><RetTime>3.0</RetTime><PeakType>BB</PeakType><Area>{a}</Area><Height>{}</Height><TimeStart>2.7</TimeStart><TimeEnd>3.3</TimeEnd><BaselineStart>0</BaselineStart><BaselineEnd>0</BaselineEnd></IntegrationResults>", a / 7.519884);
    let xml = format!("<ChemStationResult><Signal><Description>DAD1 A, Sig=254,4 Ref=off</Description>{}</Signal><Signal><Description>DAD1 B, Sig=280,4 Ref=off</Description>{}</Signal><Signal><Description>ADC1 A, pressure</Description>{}</Signal></ChemStationResult>", peak(7519.884), peak(3759.942), peak(1.0));
    for (report, baseline) in [(wide.as_slice(), false), (text.as_bytes(), false), (xml.as_bytes(), true)] {
        let mut e = Engine::default();
        let id = e.call("open", json!({ "name": "run.csv" }), csv.as_bytes()).unwrap()["id"].clone();
        let r = e.call("report", json!({ "run": id }), report).unwrap();
        assert_eq!(r["without_trace"].as_array().unwrap().len(), baseline as usize, "{r}");
        let c = e.call("compare", json!({ "run": id }), &[]).unwrap();
        for (k, want) in [(0, 7519.884), (1, 3759.942)] {
            let row = &c["signals"][k]["rows"][0];
            assert_eq!(row["their_area"], json!(want), "{c}");
            assert!(row["area_difference_percent"].as_f64().unwrap().abs() < 0.05, "{row}");
            assert_eq!(row["on_their_baseline_percent"].is_number(), baseline, "{row}");
        }
    }
}

#[test]
fn a_cut_agilent_file_is_refused() {
    let whole = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/agilent_hplc.cdf")).unwrap();
    for part in [10, 100, 1000, whole.len() / 2, whole.len() - 200] {
        assert!(Engine::default().call("open", json!({ "name": "cut.cdf" }), &whole[..part]).is_err(), "{part} bytes");
    }
}
