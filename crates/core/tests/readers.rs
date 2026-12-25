//! Files as instrument software writes them, written here so that every number is known.
use isocratic_core::{engine::Engine, io::{masslynx, table::read_table, zip::pack}, model::Run};
use serde_json::{json, Value};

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
fn the_head_of_a_new_page_does_not_end_the_run() {
    let page = "# Page 1 of 2\n# Method: test\n# Operator\n# Continued\nTime (min),Signal (mAU)\n";
    let with = |between: &str, on: f64| {
        let line = |i: usize| { let t = i as f64 / 300.0; format!("{:.5},{:.4}\n", t + if i < 890 { 0.0 } else { on }, bell(t)) };
        format!("Time (min),Signal (mAU)\n{}{between}{}", (0..890).map(line).collect::<String>(), (890..1800).map(line).collect::<String>())
    };
    let r = read_table(with(page, 0.0).as_bytes(), None).unwrap();
    assert_eq!((r.signals[0].values.len(), r.signals[0].gaps.len()), (1800, 0));
    assert!((highest(&r.signals[0].values) - 1000.0).abs() < 1e-3);
    assert!(r.notes.iter().any(|n| n.starts_with("5 lines in the middle")), "{:?}", r.notes);
    // A colon up there is no clock time: these are seconds.
    let seconds = format!("Time (s),Signal (mAU)\n{}", rows(|t, y| format!("{}{:.3},{y:.4}\n", if t == 2.0 { "# Method: test\n" } else { "" }, t * 60.0)));
    let r = read_table(seconds.as_bytes(), None).unwrap();
    assert!((r.signals[0].step_min - 1.0 / 300.0).abs() < 1e-6 && r.notes.len() == 1, "{:?}", r.notes);
    // Time that starts over is another run, and so is what comes much later.
    for (on, why) in [(-2.0, "its time starts over"), (5.0, "a gap in time")] {
        let r = read_table(with(page, on).as_bytes(), None).unwrap();
        assert_eq!(r.signals[0].values.len(), 910);
        assert!(r.notes.iter().any(|n| n.contains(why)), "{:?}", r.notes);
    }
}

#[test]
fn a_number_no_detector_gives_hides_nothing() {
    let with = |odd: fn(usize) -> bool| -> String { (0..1800).map(|i| { let t = i as f64 / 300.0; format!("{t:.5},{}\n", if odd(i) { "1e308".into() } else { format!("{:.4}", bell(t)) }) }).collect() };
    let s = read_table(format!("Time (min),Signal (mAU)\n{}", with(|i| i == 1500)).as_bytes(), None).unwrap().signals.remove(0);
    assert_eq!(isocratic_core::integrate::strays(&s), [1500]);
    assert!(read_table(format!("Time (min),Signal (mAU)\n{}", with(|i| i % 50 == 0)).as_bytes(), None).unwrap_err().to_string().contains("no detector gives"));
}

#[test]
fn a_peak_table_alone_is_refused_and_so_is_an_unclear_comma() {
    let table = "RT,Area\n1.2,100\n2.3,200\n3.1,50\n4.4,70\n5.0,80\n5.5,10\n6.0,3\n6.6,9\n7.0,1\n7.7,2\n8.0,3\n8.5,5\n";
    assert!(read_table(table.as_bytes(), None).is_err_and(|e| e.to_string().contains("table of peaks")));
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

// Files of other programs ------------------------------------------------
// The numbers for the real files come from the instrument software's own tables and exports, or
// from the bytes read by a separate Python script. docs/readers.md says which.

const UNICORN: &[u8] = include_bytes!("fixtures/unicorn.zip");
const LCD: &[u8] = include_bytes!("fixtures/labsolutions.lcd");
const DIODES: &[u8] = include_bytes!("fixtures/diodes.lcd");
const WATERS: &[u8] = include_bytes!("fixtures/masslynx.zip");
const CMBX: &[u8] = include_bytes!("fixtures/chromeleon.cmbx");
/// Trapezoids over all points of UV 1_280 in the file, in mAU ml.
const WHOLE: f64 = 3.7624172;
const EZCHROM: &[u8] = include_bytes!("fixtures/ezchrom.asc");

fn open(name: &str, b: &[u8], more: Value) -> Result<Run, String> {
    let mut p = more;
    p["name"] = json!(name);
    Engine::default().call("open", p, b).map(|v| serde_json::from_value(v).unwrap())
}

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}

/// Every way a file can arrive broken: cut short, with bytes changed, with counts blown up.
/// Any answer will do, as long as there is one.
fn endures(name: &str, b: &[u8]) {
    let (mut seed, n) = (7u64, b.len());
    let mut next = |below: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % below };
    for k in 0..40 {
        let _ = open(name, &b[..n * k / 40], json!({ "injection": null }));
    }
    for _ in 0..200 {
        let mut c = b.to_vec();
        for _ in 0..1 + next(8) {
            let at = if next(3) == 0 { next(n) } else { next(n.min(2048)) };
            let at = if next(4) == 0 { n - 1 - at.min(n - 1) } else { at };
            c[at] = [0, 0xFF, 0x7F, 0x80, next(256) as u8][next(5)];
        }
        let _ = open(name, &c, json!({ "injection": 2 }));
        let _ = Engine::default().call("inside", json!({}), &c);
    }
}

#[test]
fn a_unicorn_result_is_measured_in_millilitres_from_the_injection() {
    let r = open("pulse.zip", UNICORN, json!({})).unwrap();
    assert_eq!((r.format.as_str(), r.sample.as_str(), r.acquired.as_str()), ("UNICORN result", "Pulse 006", "2023-03-10T16:30:07.838"));
    // The UV trace comes first, whatever the file starts with.
    let names: Vec<(&str, &str)> = r.signals.iter().map(|s| (s.name.as_str(), s.units.as_str())).collect();
    assert_eq!(names[..2], [("UV 1_280", "mAU"), ("UV 2_295", "mAU")]);
    assert!(names.contains(&("Conc B", "%")) && names.contains(&("pH", "")), "{names:?}");
    assert!(r.signals.iter().all(|s| s.axis.as_deref() == Some("ml")));
    // 13.57932 ml had run before the injection, 15.770191 ml in all.
    let uv = &r.signals[0];
    close(uv.start_min, -13.57932, 1e-4);
    close(uv.time(uv.values.len() - 1), 15.770191 - 13.57932, 0.014);
    // The whole area under the 22,597 points of the file survives the even steps.
    let total: f64 = uv.values.windows(2).map(|w| (w[0] + w[1]) / 2.0 * uv.step_min).sum();
    close(total, WHOLE, WHOLE * 2e-3);
    // UNICORN's own table: 20 peaks, the first 3.3915 mAU ml at -12.21977 ml.
    assert_eq!(uv.vendor.len(), 20);
    close(uv.vendor[0].area, 3.3915, 1e-9);
    close(uv.vendor[0].retention_min, -12.21977, 1e-9);
    let kinds: Vec<(&str, &str)> = r.marks.iter().map(|m| (m.kind.as_str(), m.text.as_str())).collect();
    assert_eq!(kinds, [("injection", ""), ("fraction", "Frac"), ("fraction", "Waste")]);
    close(r.marks[0].at, 0.0, 1e-9);
    assert!(r.notes.iter().any(|n| n.contains("Volumes count from the injection")) && r.notes.iter().any(|n| n.contains("redrawn")), "{:?}", r.notes);
}

/// A bell of 100 mAU with a sigma of 0.5 ml holds 100 x 0.5 x sqrt(2 pi) mAU ml, and no factor of 60.
fn volumes(sep: char, comma: bool, unit: &str) -> String {
    let n = |v: f64| { let t = format!("{v:.4}"); if comma { t.replace('.', ",") } else { t } };
    let mut text = format!("Chrom.1{sep}{sep}Chrom.1{sep}{sep}Chrom.1{sep}\nCond{sep}{sep}UV 1_280{sep}{sep}Fraction{sep}\n{unit}{sep}mS/cm{sep}{unit}{sep}mAU{sep}{unit}{sep}Fraction\n");
    for i in 0..2400 {
        let v = i as f64 * 0.01;
        // Conductivity is written less often, so its columns end sooner.
        let cond = if i < 1200 { format!("{}{sep}{}", n(v * 2.0), n(15.0 + v)) } else { sep.to_string() };
        let mark = match i { 0 => format!("{}{sep}A1", n(10.0)), 1 => format!("{}{sep}A2", n(12.0)), 2 => format!("{}{sep}Waste", n(14.0)), _ => sep.to_string() };
        text += &format!("{cond}{sep}{}{sep}{}{sep}{mark}\n", n(v), n(100.0 * (-0.5 * ((v - 12.0) / 0.5f64).powi(2)).exp()));
    }
    text
}

#[test]
fn unicorn_text_opens_on_the_uv_and_its_areas_follow_the_unit() {
    let ideal = 100.0 * 0.5 * (2.0 * std::f64::consts::PI).sqrt();
    for (sep, comma, unit, axis, factor) in [('\t', false, "ml", Some("ml"), 1.0), (';', true, "ml", Some("ml"), 1.0), (',', false, "CV", Some("CV"), 1.0), (';', true, "min", None, 60.0)] {
        let mut e = Engine::default();
        let v = e.call("open", json!({ "name": "sec.csv" }), volumes(sep, comma, unit).as_bytes()).unwrap();
        let r: Run = serde_json::from_value(v).unwrap();
        assert_eq!((r.format.as_str(), r.signals.len(), r.signals[0].name.as_str(), r.signals[0].axis.as_deref()), ("UNICORN text", 2, "UV 1_280", axis));
        assert_eq!(r.marks.iter().map(|m| (m.at, m.text.as_str())).collect::<Vec<_>>(), [(10.0, "A1"), (12.0, "A2"), (14.0, "Waste")]);
        let out = e.call("process", json!({ "method": Engine::default().call("defaults", json!({}), &[]).unwrap(), "runs": [{ "id": r.id }] }), &[]).unwrap();
        let peaks = out["runs"][0]["peaks"].as_array().unwrap();
        assert_eq!((peaks.len(), out["axis"].as_str()), (1, axis), "{unit}");
        close(peaks[0]["area"].as_f64().unwrap() / factor, ideal, ideal * 1e-3);
        close(peaks[0]["retention_min"].as_f64().unwrap(), 12.0, 1e-3);
    }
}

#[test]
fn runs_along_different_axes_are_told_apart_and_not_compared() {
    let mut e = Engine::default();
    let ml = e.call("open", json!({ "name": "sec.txt" }), volumes('\t', false, "ml").as_bytes()).unwrap()["id"].clone();
    let min = e.call("open", json!({ "name": "lc.csv" }), format!("Time (min),mAU\n{}", rows(|t, y| format!("{t:.5},{y:.4}\n"))).as_bytes()).unwrap()["id"].clone();
    let mut method = e.call("defaults", json!({}), &[]).unwrap();
    method["compounds"] = json!([{ "name": "Antibody", "retention_min": 3.0, "window_min": 20.0 }]);
    let out = e.call("process", json!({ "method": method, "runs": [{ "id": min, "role": "standard", "amount": 1 }, { "id": ml }] }), &[]).unwrap();
    assert!(out["axis"].is_null());
    assert_eq!((out["problems"].as_array().unwrap().len(), out["failed"].as_u64().unwrap() >= 1), (1, true));
    let said = out["problems"][0]["problem"].as_str().unwrap();
    assert!(out["problems"][0]["run"] == ml && said.contains("measured in ml") && said.contains("counts in min"), "{said}");
    // The window would reach both peaks. The one in millilitres is not the compound all the same.
    assert_eq!(out["runs"][0]["amounts"][0]["peak"], 0);
    assert!(out["runs"][1]["amounts"][0]["peak"].is_null() && out["runs"][1]["peaks"].as_array().unwrap().len() == 1);
}

#[test]
fn a_labsolutions_file_gives_the_numbers_labsolutions_prints() {
    let r = open("run.lcd", LCD, json!({})).unwrap();
    assert_eq!((r.format.as_str(), r.sample.as_str(), r.signals.len(), r.acquired.as_str()), ("Shimadzu LabSolutions", "STD 1 100", 3, "2023-08-02 15:08:21 UTC"));
    let first = |k: usize| (r.signals[k].name.as_str(), r.signals[k].units.as_str(), r.signals[k].values.len());
    assert_eq!([first(0), first(1), first(2)], [("Detector A-Ch1, 260 nm", "mV", 3359), ("Detector A-Ch2, 210 nm", "mV", 3359), ("Detector B-Ch1", "mV", 3360)]);
    for (k, start, value, most, at) in [(0, 0.0183333, 0.119209, 1.714468, 15.36), (1, 0.0183333, 0.137591, 187.273335, 15.36), (2, 0.0083333, 0.0240096, 49.643501, 11.391667)] {
        let s = &r.signals[k];
        close(s.start_min, start, 1e-6);
        close(s.values[1000], value, 1e-6);
        close(highest(&s.values), most, 1e-6);
        close(s.time(s.values.iter().position(|v| *v == highest(&s.values)).unwrap()), at, 1e-2);
    }
}

/// Spectra, and nothing else. The diodes do not stand at even steps, so each has a wavelength of its own.
#[test]
fn a_labsolutions_file_with_only_spectra_opens_on_a_trace_of_them() {
    let mut e = Engine::default();
    let answer = e.call("open", json!({ "name": "diodes.lcd" }), DIODES).unwrap();
    let id = answer["id"].clone();
    let r: Run = serde_json::from_value(answer).unwrap();
    let s = r.spectra.as_ref().unwrap();
    let mut row = |i: usize| -> Vec<f64> {
        let v = e.call("spectrum", json!({ "run": id, "at_min": s.time(i) }), &[]).unwrap();
        serde_json::from_value(v["values"].clone()).unwrap()
    };
    assert_eq!((s.times, s.wavelengths, s.units.as_str(), s.nms.len()), (60, 488, "mAU", 488));
    close(s.step_min, 0.64 / 60.0, 1e-12);
    assert_eq!((s.nm(0), s.nm(9), s.nm(487)), (189.17, 200.27, 800.67));
    // The tallest point of the original, 978,777 microabsorbance units at 200.27 nm.
    let rows: Vec<Vec<f64>> = (0..60).map(&mut row).collect();
    let most = rows.iter().flatten().cloned().fold(0.0, f64::max);
    close(most, 978.777, 1e-3);
    assert_eq!(rows[30][s.column_at(200.0)], most);
    // Every diode is found by its own wavelength, and the nearest one between two.
    assert!((0..488).all(|j| s.column_at(s.nm(j)) == j && s.column_at(s.nm(j) + 0.4) == j));
    assert_eq!((r.signals.len(), r.signals[0].name.as_str()), (1, "254 nm, 4 nm wide"));
    let mean = |i: usize| [252.35, 253.6, 254.85].iter().map(|nm| rows[i][s.column_at(*nm)]).sum::<f64>() / 3.0;
    (0..60).for_each(|i| close(r.signals[0].values[i], mean(i), 1e-4));
}

/// The same bytes with some of them changed for others, as many times as they are there.
fn swapped(b: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let (mut out, mut n) = (b.to_vec(), 0);
    for i in 0..b.len() - from.len() {
        if b[i..].starts_with(from) {
            out[i..i + to.len()].copy_from_slice(to);
            n += 1;
        }
    }
    assert!(n > 0, "{} is not there", String::from_utf8_lossy(from));
    out
}

/// Two real files that strangers posted were laid out like these, and were called damaged.
#[test]
fn spectra_from_a_greek_computer_and_from_an_older_labsolutions_open_too() {
    let whole = include_bytes!("fixtures/diodes.lcd");
    let read = |b: &[u8]| isocratic_core::io::shimadzu::read(b).unwrap().spectra.unwrap();
    let right = read(whole);
    // LabSolutions translates its units. The Greek letter for m looks like the sign for a millionth.
    let greek = swapped(&swapped(whole, b"<Unit>mAU</Unit>", b"<Unit>\xECAU</Unit>"), b"<Unit>nm</Unit>", b"<Unit>\xED\xEC</Unit>");
    // Older versions describe the spectra only as text within the text, and give the wavelengths no axis.
    let older = swapped(&swapped(whole, b"<DII ", b"<DIX "), b"Axis ID=\"2\"", b"Axis ID=\"9\"");
    for (what, b) in [("Greek", greek), ("older", older)] {
        let s = read(&b);
        assert_eq!((s.units.as_str(), s.times, s.wavelengths, s.step_min), ("mAU", right.times, right.wavelengths, right.step_min), "{what}");
        assert!(s.values == right.values && s.nms == right.nms && s.nm(100) == right.nm(100), "{what}");
    }
    // A layout nobody has seen is refused, and nobody is told that the file is broken.
    let e = open("a.lcd", &swapped(whole, b"<Rate>640</Rate>", b"<Rate>641</Rate>"), json!({})).unwrap_err();
    assert!(e.contains("how far apart") && e.contains("Export Data") && !e.contains("damaged"), "{e}");
}

/// The trace files of a simulated MassLynx run: their list, then one file for each. The layout is the one
/// of real runs, which samples.rs checks.
fn waters(channels: &[(u32, &str, &str)], y: impl Fn(usize, usize) -> f32) -> Vec<(String, Vec<u8>)> {
    let head = |size: u16, names: [&str; 2]| {
        let mut h: Vec<u8> = [128u16, 1, size, 2].iter().flat_map(|v| v.to_le_bytes()).collect();
        h.resize(32, 0);
        for n in names {
            let at = h.len();
            h.extend([0; 6]);
            h.extend(n.as_bytes());
            h.resize(at + 48, 0);
        }
        h
    };
    let mut list = head(85, ["Flags", "Description"]);
    let mut out = vec![];
    for (k, (kind, name, more)) in channels.iter().enumerate() {
        let at = list.len();
        list.extend(kind.to_le_bytes());
        list.extend(name.bytes());
        list.push(0);
        list.extend(more.bytes());
        list.resize(at + 85, 0);
        let mut b = head(8, ["Time", "Intensity"]);
        (0..600).for_each(|i| b.extend([i as f32 / 300.0, y(k, i)].iter().flat_map(|v| v.to_le_bytes())));
        out.push((format!("_CHRO{:03}.DAT", k + 1), b));
    }
    out.push(("_CHROMS.INF".into(), list));
    out
}

/// What the page and the terminal do with a folder: ask which files matter, then pack those.
fn folder(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let names: Vec<(String, usize)> = files.iter().map(|f| (f.0.clone(), f.1.len())).collect();
    let functions = files.iter().find(|f| f.0.ends_with("_FUNCTNS.INF")).map_or(vec![], |f| f.1.clone());
    masslynx::pack(masslynx::wanted(&names, &functions).into_iter().map(|i| files[i].clone()).collect()).unwrap()
}

#[test]
fn a_masslynx_run_gives_absorbance_first_and_says_what_it_leaves_out() {
    let peak = |i: usize| (-0.5 * ((i as f32 - 300.0) / 10.0).powi(2)).exp();
    let mut files = waters(&[(4, "System Pressure", "$CC$,1.000000,3,0,0,psi"), (1, "(2) ELSD Signal", "$CC$,999.999939,3,0,0,LSU"), (1, "(3) PDA Ch1 254nm@4.8nm", "$CC$,1000000.000000,3,0,1,AU"), (1, "Channel 4", "")], |k, i| [6000.0, 800.0 * peak(i), 250_000.0 * peak(i), 3.0 + peak(i)][k]);
    files.push(("_HEADER.TXT".into(), b"$$ Acquired Name: Blend 7\r\n$$ Acquired Date: 06-Aug-2021\r\n$$ Acquired Time: 10:52:20\r\n$$ User Name: \r\n$$ Inlet Method: C:\\Data\\Fast_5min\r\n".to_vec()));
    // Two functions: a mass spectrum and a diode array. The first is never even asked for.
    let mut functions = vec![0u8; 832];
    functions[416] = 0x0C;
    functions[417] = 0x24;
    files.extend([("_FUNCTNS.INF".to_string(), functions), ("_FUNC001.IDX".into(), vec![1; 220]), ("_FUNC001.DAT".into(), vec![1; 9999])]);
    let packed = folder(&files);
    assert!(!String::from_utf8_lossy(&packed).contains("_FUNC001"));
    let r = open("Blend 7.raw", &packed, json!({})).unwrap();
    assert_eq!((r.format.as_str(), r.sample.as_str(), r.acquired.as_str(), r.method.as_str()), ("Waters MassLynx", "Blend 7", "2021-08-06 10:52:20", "Fast_5min"));
    let seen: Vec<_> = r.signals.iter().map(|s| (s.name.as_str(), s.units.as_str(), s.values[300].round())).collect();
    assert_eq!(seen, [("PDA Ch1 254nm@4.8nm", "mAU", 250.0), ("ELSD Signal", "LSU", 800.0), ("Channel 4", "units", 4.0)]);
    close(r.signals[0].step_min, 1.0 / 300.0, 1e-8);
    for part in ["gives a scale of 1000 for ELSD Signal", "holds mass spectra", "holds System Pressure, which tells about the instrument"] {
        assert!(r.notes.iter().any(|n| n.contains(part)), "{part}: {:?}", r.notes);
    }
    // The same files in another order, with folders before them, are the same run.
    files.reverse();
    files.iter_mut().for_each(|f| f.0 = format!("somewhere/Blend 7.raw/{}", f.0));
    assert_eq!(folder(&files), packed);
    // Nothing but the pump: refused, and it says what is there.
    let e = open("b.raw", &folder(&waters(&[(4, "System Pressure", "$CC$,1.0,3,0,0,psi")], |_, _| 6000.0)), json!({})).unwrap_err();
    assert!(e.contains("holds traces of the instrument itself, and no trace of another detector"), "{e}");
    // One file of a run by itself.
    let e = open("_CHRO001.DAT", &waters(&[(1, "A", "")], |_, _| 1.0)[0].1, json!({})).unwrap_err();
    assert!(e.contains("Open the whole folder"), "{e}");
}

#[test]
fn a_masslynx_folder_that_was_zipped_opens_too() {
    let mut e = Engine::default();
    assert!(e.call("inside", json!({}), WATERS).unwrap()["injections"].is_null());
    let answer = e.call("open", json!({ "name": "masslynx.zip" }), WATERS).unwrap();
    let id = answer["id"].clone();
    let r: Run = serde_json::from_value(answer).unwrap();
    let s = r.spectra.as_ref().unwrap();
    assert_eq!((s.times, s.wavelengths, s.start_nm, s.step_nm, s.units.as_str(), s.nms.len()), (60, 191, 210.21, 1.0, "mAU", 0));
    let row = |e: &mut Engine, t: f64| -> Vec<f64> { serde_json::from_value(e.call("spectrum", json!({ "run": id, "at_min": t }), &[]).unwrap()["values"].clone()).unwrap() };
    // Three values and the tallest one, read from the original by a script of its own (docs/readers.md).
    assert_eq!(row(&mut e, 0.9875)[..3], [-201.248, -183.648, -165.632]);
    let top = e.call("highest", json!({ "run": id }), &[]).unwrap();
    assert_eq!((top["highest"].as_f64(), top["highest_nm"].as_f64()), (Some(1207.36), Some(283.21)));
    close(top["highest_at_min"].as_f64().unwrap(), 1.00003, 1e-5);
    // Two folders in one archive are two runs.
    let named = |dir: &str| waters(&[(1, "UV", "$CC$,1000000.0,3,0,1,AU")], |_, i| i as f32).into_iter().map(|(n, b)| (format!("{dir}/{n}"), b)).collect::<Vec<_>>();
    let both = isocratic_core::io::zip::pack(&[named("day/one.raw"), named("day/two.raw")].concat(), true).unwrap();
    assert_eq!(e.call("inside", json!({}), &both).unwrap()["injections"], json!([{ "number": 1, "name": "one.raw", "empty": false }, { "number": 2, "name": "two.raw", "empty": false }]));
    assert_eq!(open("day.zip", &both, json!({ "injection": 2 })).unwrap().signals.len(), 1);
}

/// The checksums of a zip catch most damage. So here the files inside are damaged before they are packed.
#[test]
fn damaged_masslynx_files_get_an_answer() {
    let z = isocratic_core::io::zip::Zip::read(WATERS).unwrap();
    let mut files: Vec<(String, Vec<u8>)> = z.parts.iter().map(|p| (p.base().to_string(), p.unpack(&mut (1 << 30)).unwrap())).collect();
    files.extend(waters(&[(1, "UV", "$CC$,1000000.0,3,0,1,AU"), (1, "B", "$CC$,,,")], |_, i| i as f32));
    let (mut seed, n) = (11u64, files.len());
    let mut next = |below: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % below };
    for _ in 0..300 {
        let mut some = files.clone();
        for _ in 0..1 + next(4) {
            let f = &mut some[next(n)].1;
            // Most of what steers the reader stands at the front.
            let at = if next(2) == 0 { next(f.len().min(220)) } else { next(f.len()) };
            match next(3) { 0 => f.truncate(at.max(1)), 1 => f[at] = next(256) as u8, _ => f[at..].iter_mut().take(4).for_each(|b| *b = 0xFF) }
        }
        let _ = open("a.raw", &folder(&some), json!({}));
    }
}

#[test]
fn a_chromeleon_archive_lists_its_injections_and_opens_the_one_asked_for() {
    let mut e = Engine::default();
    let list = e.call("inside", json!({}), CMBX).unwrap();
    assert_eq!(list["injections"], json!([
        { "number": 1, "name": "Blank-water", "empty": true },
        { "number": 2, "name": "200uL of each std sugar standard mix  L1", "empty": false },
        { "number": 3, "name": "50-fold sugar standard mix  L7", "empty": false }]));
    assert!(e.call("inside", json!({}), UNICORN).unwrap()["injections"].is_null() && e.call("inside", json!({}), LCD).unwrap()["injections"].is_null());
    let said = open("s.cmbx", CMBX, json!({})).unwrap_err();
    assert!(said.contains("holds 2 injections") && said.contains("2 (200uL"), "{said}");
    assert!(open("s.cmbx", CMBX, json!({ "injection": 1 })).unwrap_err().contains("holds no signal"));
    assert!(open("s.cmbx", CMBX, json!({ "injection": 9 })).is_err() && open("s.cmbx", CMBX, json!({ "injection": 0 })).is_err());
    assert!(open("run.lcd", LCD, json!({ "injection": 1 })).unwrap_err().contains("holds one run"));
    // The numbers are those of Chromeleon's own text export of this injection.
    let r = open("s.cmbx", CMBX, json!({ "injection": 2 })).unwrap();
    let s = &r.signals[0];
    assert_eq!((r.injection, s.name.as_str(), s.values.len()), (Some(2), "ED_1", 9241));
    close(s.start_min, 0.0005, 1e-9);
    close(s.time(9240), 77.0005, 1e-6);
    close(s.values[0], 0.00255, 1e-7);
    close(s.values[1000], -0.52875, 1e-7);
    close(highest(&s.values), 498.022757, 1e-6);
    assert_eq!(open("s.cmbx", CMBX, json!({ "injection": "50-fold sugar standard mix  L7" })).unwrap().injection, Some(3));
}

#[test]
fn ezchrom_text_opens_every_channel() {
    let r = open("run.asc", EZCHROM, json!({})).unwrap();
    assert_eq!((r.format.as_str(), r.sample.as_str(), r.signals.len()), ("EZChrom text", "05_25_BB", 2));
    // 6,001 points at 2 Hz are 50 minutes.
    for s in &r.signals {
        assert_eq!((s.values.len(), s.units.as_str(), s.axis.as_ref()), (6001, "mV", None));
        close(s.time(6000), 50.0, 1e-9);
    }
    close(highest(&r.signals[0].values), 45.257, 1e-3);
}

#[test]
fn a_chemstation_report_is_not_a_trace() {
    // Peak, time, kind, width, area, height, share: in UTF-16, as ChemStation prints it.
    let text: String = (1..60).map(|i| format!("{i},{:.4},\"BB\",0.0512,{:.4},{:.4},1.6949\r\n", 0.4 * i as f64, 900.0 + i as f64, 250.0 - i as f64)).collect();
    let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    for b in [text.as_bytes(), &wide, include_bytes!("fixtures/chemstation/REPORT01.CSV")] {
        let said = open("REPORT01.CSV", b, json!({})).unwrap_err();
        assert!(said.contains("peak table") && said.contains(".ch"), "{said}");
    }
}

#[test]
fn what_a_run_folder_holds_besides_its_traces_is_said() {
    let mut e = Engine::default();
    let text = format!("Time (min),mAU\n{}", rows(|t, y| format!("{t:.5},{y:.4}\n")));
    let r = e.call("open", json!({ "name": "a.csv", "beside": ["DAD1.UV", "MSD1.MS", "RUN.LOG"] }), text.as_bytes()).unwrap();
    assert_eq!(r["beside"], json!(["DAD1.UV", "MSD1.MS"]));
    assert_eq!(r["notes"], json!(["The folder also holds diode-array spectra and mass spectra, which are not shown."]));
    let r = e.call("open", json!({ "name": "b.csv", "beside": ["RUN.LOG"] }), text.replace("mAU", "mV").as_bytes()).unwrap();
    assert!(r["notes"].as_array().is_none_or(|n| n.is_empty()));
}

/// Some LabSolutions exports print the diode-array part in thousandths of what its unit says.
#[test]
fn diode_array_text_in_the_wrong_scale_is_put_right_and_said() {
    let part = |ch: u8, by: f64| format!("[PDA Multi Chromatogram(Ch{ch})]\nInterval(msec)\t200\nIntensity Units\tmAU\nIntensity Multiplier\t1\nWavelength(nm)\t{}\nR.Time (min)\tIntensity\n{}\n", 200 + 14 * ch as u32, rows(|t, y| format!("{t:.5}\t{:.0}\n", y * by)));
    let head = "[Header]\nApplication Name\tLabSolutions\n\n";
    // No detector shows 1,000,000 mAU, so both channels are a thousand times too large.
    let r = open("pda.txt", format!("{head}{}{}", part(1, 1000.0), part(2, 2.0)).as_bytes(), json!({})).unwrap();
    assert_eq!(r.signals.len(), 2);
    close(highest(&r.signals[0].values), 1000.0, 1e-6);
    close(highest(&r.signals[1].values), 2.0, 1e-6);
    assert!(r.notes.iter().any(|n| n.contains("1,000") || n.contains("thousand")), "{:?}", r.notes);
}

#[test]
fn files_without_a_trace_are_refused_by_name_with_a_way_out() {
    let thermo: Vec<u8> = [&[0x01, 0xA1][..], &"Finnigan".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>(), &[0; 64]].concat();
    for (name, b, says) in [("a.pdf", &b"%PDF-1.7\n1 0 obj"[..], "This is a PDF"), ("a.png", b"\x89PNG\r\n\x1a\n\0\0", "This is a picture"), ("a.jpg", b"\xff\xd8\xff\xe0\0\x10JFIF", "This is a picture"), ("a.raw", &thermo, "Thermo Xcalibur")] {
        let said = open(name, b, json!({})).unwrap_err();
        assert!(said.contains(says) && said.contains("AIA/ANDI"), "{name}: {said}");
    }
}

/// Some detectors write the signal first and the time second. It is the same run.
#[test]
fn a_table_with_the_signal_before_the_time_opens() {
    for (sep, comma) in [(',', false), (';', true), ('\t', false)] {
        let n = |v: f64| if comma { format!("{v:.4}").replace('.', ",") } else { format!("{v:.4}") };
        let both = |turned: bool| {
            let row = |t: &str, y: &str| if turned { format!("{y}{sep}{t}\n") } else { format!("{t}{sep}{y}\n") };
            (0..600).fold(row("Time (min)", "Signal (mAU)"), |s, i| s + &row(&n(i as f64 / 100.0), &n(bell(i as f64 / 100.0))))
        };
        let (plain, turned) = (open("a.csv", both(false).as_bytes(), json!({})).unwrap(), open("a.csv", both(true).as_bytes(), json!({})).unwrap());
        assert_eq!(plain.signals[0].values, turned.signals[0].values);
        assert_eq!((plain.signals[0].step_min, &plain.signals[0].units), (turned.signals[0].step_min, &turned.signals[0].units));
    }
}

#[test]
fn broken_files_are_answered_and_never_crash() {
    for (name, b) in [("a.zip", UNICORN), ("a.lcd", LCD), ("b.lcd", DIODES), ("c.raw", WATERS), ("a.cmbx", CMBX), ("a.asc", EZCHROM)] {
        endures(name, b);
    }
    for head in [&b"PK\x03\x04"[..], &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1], b"Version:\t3\nMaxchannels:\t99999999999\n"] {
        assert!(open("a", head, json!({})).is_err());
        let mut b = head.to_vec();
        b.resize(4096, 0xFF);
        assert!(open("a", &b, json!({})).is_err());
    }
    // One point, no numbers, and what is not a number.
    for row in ["", "0.0\t1.0\n", "nan\tnan\n0.1\tinf\n", &"1.0\t5.0\n".repeat(100)] {
        assert!(open("a.txt", format!("Chrom.1\t\nUV\t\nml\tmAU\n{row}").as_bytes(), json!({})).is_err(), "{row}");
    }
}

/// A zip that says a small member unpacks to gigabytes, and one that really would.
#[test]
fn a_zip_bomb_is_refused() {
    let mut z = vec![];
    let (name, packed) = (b"Chrom.1.Xml", miniz_zeros());
    let head = |sig: u32, size: u32| -> Vec<u8> {
        let mut h = sig.to_le_bytes().to_vec();
        if sig == 0x0201_4B50 { h.extend([45, 0]); }
        h.extend([45, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        h.extend((packed.len() as u32).to_le_bytes());
        h.extend(size.to_le_bytes());
        h.extend((name.len() as u16).to_le_bytes());
        h.extend([0, 0]);
        if sig == 0x0201_4B50 { h.extend([0; 14]); }
        h.extend(name);
        h
    };
    let size = 600u32 << 20;
    z.extend(head(0x0403_4B50, size));
    z.extend(&packed);
    let at = z.len() as u32;
    let list = head(0x0201_4B50, size);
    z.extend(&list);
    z.extend([0x50, 0x4B, 5, 6, 0, 0, 0, 0, 1, 0, 1, 0]);
    z.extend((list.len() as u32).to_le_bytes());
    z.extend(at.to_le_bytes());
    z.extend([0, 0]);
    let said = open("bomb.zip", &z, json!({})).unwrap_err();
    assert!(said.contains("larger than any trace"), "{said}");
}

/// 600 MB of zeros, packed by hand: one stored literal, then the longest repeat over and over.
fn miniz_zeros() -> Vec<u8> {
    let (mut out, mut hold, mut n) = (vec![], 0u64, 0);
    let mut put = |v: u64, bits: u32| { hold |= v << n; n += bits; while n >= 8 { out.push(hold as u8); hold >>= 8; n -= 8; } };
    put(0b011, 3); // last block, fixed codes
    put(0b0000_1100, 8); // the byte 0
    for _ in 0..(600 << 20) / 258 {
        put(0b1010_0011, 8); // length 258
        put(0, 5); // distance 1
    }
    put(0, 7);
    put(0, 8);
    out
}

// One run, written in the ways people and programs write it -------------------------------------

/// The run behind all of these: 1,201 points, one a second, a peak of 1,500.25 at 6 min and one of
/// 310.5 at 9 min on a level of -2.75.
fn known(i: usize) -> f64 {
    let (t, bell) = (i as f64 / 60.0, |t: f64, at: f64, width: f64| (-0.5 * ((t - at) / width).powi(2)).exp());
    1500.25 * bell(t, 6.0, 0.08) + 310.5 * bell(t, 9.0, 0.1) - 2.75
}

fn lines(line: impl Fn(usize) -> String) -> String {
    (0..1201).map(|i| line(i) + "\n").collect()
}

/// Opens the text and compares every point of a signal with the run it was written from.
fn is_known(what: &str, b: &[u8], signal: usize, name: &str, units: &str) -> Run {
    let r = open("run.txt", b, json!({})).unwrap_or_else(|e| panic!("{what}: {e}"));
    let s = &r.signals[signal];
    assert_eq!((s.name.as_str(), s.units.as_str(), s.values.len()), (name, units, 1201), "{what}");
    assert!(s.start_min.abs() < 0.001 && (s.step_min - 1.0 / 60.0).abs() < 1e-5, "{what}: {} {}", s.start_min, s.step_min);
    let worst = s.values.iter().enumerate().map(|(i, v)| (v - known(i)).abs()).fold(0.0, f64::max);
    assert!(worst < 0.001, "{what}: off by {worst}");
    r
}

/// A number with a sign between its thousands and one before its decimals.
fn grouped(v: f64, group: &str, point: &str) -> String {
    let s = format!("{:.4}", v.abs());
    let (whole, rest) = s.split_once('.').unwrap();
    let whole = if whole.len() > 3 { format!("{}{group}{}", &whole[..whole.len() - 3], &whole[whole.len() - 3..]) } else { whole.into() };
    format!("{}{whole}{point}{rest}", if v < 0.0 { "-" } else { "" })
}

#[test]
fn numbers_are_read_however_they_are_written() {
    let comma = |s: String| s.replace('.', ",");
    let minute = |i: usize| i as f64 / 60.0;
    let head = "Time (min);Signal (mAU)\n";
    // A plain space between thousands used to cut the top off a peak.
    for (what, group) in [("space", " "), ("narrow space", "\u{202f}"), ("full stop", ".")] {
        is_known(what, format!("{head}{}", lines(|i| format!("{};{}", comma(format!("{:.5}", minute(i))), grouped(known(i), group, ",")))).as_bytes(), 0, "Signal", "mAU");
    }
    for (what, group) in [("apostrophe", "'"), ("comma", ",")] {
        is_known(what, format!("{head}{}", lines(|i| format!("{:.5};{}", minute(i), grouped(known(i), group, ".")))).as_bytes(), 0, "Signal", "mAU");
    }
    is_known("exponents with a comma", format!("{head}{}", lines(|i| comma(format!("{:.7E};{:.7E}", minute(i), known(i))))).as_bytes(), 0, "Signal", "mAU");
    is_known("a typographic minus", format!("{head}{}", lines(|i| format!("{:.5};{:.4}", minute(i), known(i)).replace('-', "\u{2212}"))).as_bytes(), 0, "Signal", "mAU");
    // Commas for both cannot be told apart, and used to open as three signals of nonsense.
    let both = format!("Time (min),Signal (mAU)\n{}", lines(|i| comma(format!("{:.5}", minute(i))) + "," + &comma(format!("{:.4}", known(i)))));
    assert!(open("a.csv", both.as_bytes(), json!({})).unwrap_err().contains("comma stands both"));
}

#[test]
fn text_is_read_in_any_encoding_and_with_any_line_end() {
    let text = format!("Time (min)\tSignal (mAU)\r\n{}", lines(|i| format!("{:.5}\t{:.4}", i as f64 / 60.0, known(i))).replace('\n', "\r\n"));
    let two = |high_first: bool| -> Vec<u8> { text.encode_utf16().flat_map(|u| if high_first { u.to_be_bytes() } else { u.to_le_bytes() }).collect() };
    let marked = |mark: &[u8], b: Vec<u8>| [mark.to_vec(), b].concat();
    for (what, b) in [
        ("UTF-8", text.clone().into_bytes()), ("UTF-8 with a mark", marked(b"\xEF\xBB\xBF", text.clone().into_bytes())),
        ("UTF-16", two(false)), ("UTF-16, high byte first", two(true)), ("UTF-16 with a mark", marked(b"\xFF\xFE", two(false))), ("the other mark", marked(b"\xFE\xFF", two(true))),
        ("old Mac line ends", text.replace("\r\n", "\r").into_bytes()), ("Unix line ends", text.replace("\r\n", "\n").into_bytes()),
    ] {
        is_known(what, &b, 0, "Signal", "mAU");
    }
    // One byte a letter, as older programs write "µ".
    let old: Vec<u8> = text.replace("mAU", "\u{b5}V").chars().map(|c| c as u8).collect();
    is_known("Latin-1", &old, 0, "Signal", "\u{b5}V");
}

#[test]
fn headings_are_understood_on_one_line_or_three_and_in_other_languages() {
    let plain = |head: &str, sep: &str| format!("{head}\n{}", lines(|i| format!("{:.5}{sep}{:.4}", i as f64 / 60.0, known(i))));
    for (what, head, sep, name) in [
        ("units on their own line", "Time;Signal\n[min];[mAU]", ";", "Signal"), ("nothing but units", "min;mAU", ";", "Signal"),
        ("Origin", "Time\tAbsorbance\nmin\tmAU\n\tMix 0.5 mM", "\t", "Mix 0.5 mM"), ("a heading Excel broke in two", "\"Time\n(min)\",\"Signal\n(mAU)\"", ",", "Signal"),
        ("an inch in a name", "Column 5\" C18,batch 2\nTime (min),Signal (mAU)", ",", "Signal"), ("a line for Excel", "sep=;\nTime (min);Signal (mAU)", ";", "Signal"),
        ("German", "Retentionszeit (Minuten);Signal (mAU)", ";", "Signal"), ("French", "Temps (minutes);Signal (mAU)", ";", "Signal"), ("Spanish", "Tiempo (minutos);Se\u{f1}al (mAU)", ";", "Se\u{f1}al"),
        ("Japanese", "\u{6642}\u{9593} (\u{5206});\u{5f37}\u{5ea6} (mAU)", ";", "\u{5f37}\u{5ea6}"), ("Chinese", "\u{65f6}\u{95f4} (\u{5206}\u{949f});\u{4fe1}\u{53f7} (mAU)", ";", "\u{4fe1}\u{53f7}"),
        ("Italian", "Tempo (minuti);Segnale (mAU)", ";", "Segnale"), ("Portuguese", "Tempo (minutos);Sinal (mAU)", ";", "Sinal"), ("Dutch", "Tijd (minuten);Signaal (mAU)", ";", "Signaal"), ("Korean", "\u{c2dc}\u{ac04} (\u{bd84});\u{c2e0}\u{d638} (mAU)", ";", "\u{c2e0}\u{d638}"),
    ] {
        let r = is_known(what, plain(head, sep).as_bytes(), 0, name, "mAU");
        assert!(r.notes.is_empty(), "{what}: {:?}", r.notes);
    }
    // The time need not come first, and saying it twice makes no second signal.
    let other = |head: &str, line: &dyn Fn(usize) -> String| format!("{head}\n{}", lines(line));
    let at = |i: usize| i as f64 / 60.0;
    is_known("text first", other("Sample;Time (min);Signal (mAU)", &|i| format!("Tablet;{:.5};{:.4}", at(i), known(i))).as_bytes(), 0, "Signal", "mAU");
    is_known("time in the middle", other("UV (mAU);Time (min);FLD (LU)", &|i| format!("{:.4};{:.5};{i}", known(i), at(i))).as_bytes(), 0, "UV", "mAU");
    let r = is_known("minutes and seconds", other("Time (min),Time (s),Signal (mAU)", &|i| format!("{:.5},{i},{:.4}", at(i), known(i))).as_bytes(), 0, "Signal", "mAU");
    assert_eq!(r.signals.len(), 1);
    let r = open("a.csv", other("ml,min,UV (mAU)", &|i| format!("{:.5},{:.5},{:.4}", at(i), 2.0 * at(i), known(i))).as_bytes(), json!({})).unwrap();
    assert_eq!((r.signals.len(), r.signals[0].axis.as_deref(), r.signals[0].name.as_str()), (1, Some("ml"), "UV"));
    // A second or a tenth of one is no tenth of a minute: 1,200 minutes would be a day of running.
    let r = open("a.csv", format!("Time,Signal\n{}", (0..12001).map(|i| format!("{:.1},{}\n", i as f64 / 10.0, i % 7)).collect::<String>()).as_bytes(), json!({})).unwrap();
    assert!((r.signals[0].step_min * 12000.0 - 20.0).abs() < 1e-6 && r.notes[0].contains("as seconds"));
}

/// As Origin and many a spreadsheet hold them: every trace with its own times beside it.
#[test]
fn traces_side_by_side_keep_their_own_times() {
    let (long, short) = (|i: usize| format!("{:.5}\t{:.4}", i as f64 / 60.0, known(i)), |i: usize| if i < 900 { format!("{:.5}\t{:.4}", i as f64 / 60.0 + 0.004, 90.0 - i as f64 / 10.0) } else { "\t".into() });
    let check = |r: &Run, long: usize| {
        let (a, b) = (&r.signals[long], &r.signals[1 - long]);
        assert_eq!((r.signals.len(), a.values.len(), b.values.len()), (2, 1201, 900));
        assert!(a.values.iter().enumerate().all(|(i, v)| (v - known(i)).abs() < 0.001));
        assert!((b.start_min - 0.004).abs() < 1e-6 && (b.values[899] - 0.1).abs() < 1e-3, "{} {}", b.start_min, b.values[899]);
    };
    let head = "Time\tAbs\tTime\tAbs\nmin\tmAU\tmin\tmAU\n\tFirst\t\tSecond\n";
    let r = is_known("side by side", format!("{head}{}", lines(|i| format!("{}\t{}", long(i), short(i)))).as_bytes(), 0, "First", "mAU");
    check(&r, 0);
    assert!(r.notes.is_empty() && r.signals[1].name == "Second", "{:?}", r.notes);
    // The first one ends early. The second must not end with it.
    let r = is_known("the shorter one first", format!("{head}{}", lines(|i| format!("{}\t{}", short(i), long(i)))).as_bytes(), 1, "Second", "mAU");
    check(&r, 1);
    check(&is_known("without a heading", lines(|i| format!("{}\t{}", long(i), short(i))).as_bytes(), 0, "Signal 1", "units"), 0);
}

#[test]
fn a_column_for_every_wavelength_becomes_spectra() {
    let nm: Vec<f64> = (0..51).map(|j| 200.0 + 4.0 * j as f64 + 0.6 * (j as f64).sin()).collect();
    let head = |first: &str| format!("{first}\t{}\n", nm.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join("\t"));
    let body = lines(|i| format!("{:.5}\t{}", i as f64 / 60.0, (0..51).map(|j| format!("{:.4}", known(i) * j as f64 / 50.0)).collect::<Vec<_>>().join("\t")));
    // Diodes do not stand at even steps, and Waters writes "Time" on a line of its own.
    for text in [head("Time (min)") + &body, format!("\"Channel Id\"\t\"Channel Description\"\t\"Det. Units\"\n12\t\"2998 (200-400)nm\"\t\"AU\"\n{}Time\n{body}", head("Wavelength"))] {
        // Asked of the reader, as the engine keeps the many numbers to itself.
        let r = read_table(text.as_bytes(), None).unwrap();
        let s = r.spectra.as_ref().expect("spectra");
        assert_eq!((s.times, s.wavelengths), (1201, 51));
        assert!((s.nm(17) - nm[17]).abs() < 0.001 && (s.row(360)[50] as f64 - known(360)).abs() < 0.01);
    }
}

#[test]
fn what_is_no_trace_is_refused_with_a_reason() {
    let at = |i: usize| i as f64 / 60.0;
    let peaks: String = (0..45).map(|i| format!("{:.3};{};{}\n", 1.0 + i as f64 * 0.4, 100 + 7 * i, 5 + i)).collect();
    for (what, text, says) in [
        ("a peak table", format!("Time;Area;Height\n{peaks}"), "table of peaks"), ("one in German", format!("Zeit;Fl\u{e4}che;H\u{f6}he\n{peaks}"), "table of peaks"),
        ("a spectrum", format!("Wavelength (nm),Abs\n{}", (200..800).map(|i| format!("{i},{}\n", i % 9)).collect::<String>()), "a wavelength, not a time"),
        ("one column", lines(|i| format!("{:.4}", known(i))), "no times"), ("nothing", String::new(), "empty"), ("blank lines", " \n;;;\n".into(), "empty"),
        ("backwards", lines(|i| format!("{:.5},{:.4}", at(1200 - i), known(i))), "backwards"),
        ("one step back", lines(|i| format!("{:.5},{:.4}", at(if i == 700 { 690 } else { i }), known(i))), "goes back from"),
        ("two samples in one column", format!("Time (min),Sample,Signal\n{}", lines(|i| format!("{0:.5},S1,{1:.4}\n{0:.5},S2,5", at(i), known(i)))), "told apart by the column \"Sample\""),
    ] {
        let e = open("a.txt", text.as_bytes(), json!({})).err().unwrap_or_else(|| panic!("{what} opened"));
        assert!(e.contains(says), "{what}: {e}");
    }
}

/// Agilent writes the number of spectra when a run ends. A run that was broken off has none, and all
/// it recorded until then.
#[test]
fn an_agilent_run_that_was_broken_off_keeps_its_spectra() {
    let make = |finished: bool| {
        let mut b = vec![0u8; 4096];
        b[..4].copy_from_slice(b"\x03131");
        let ends = |n: usize| 4096 + n * (22 + 2 * 21);
        b[0x108..0x10C].copy_from_slice(&9u32.to_be_bytes());
        b[0xC0D..0xC15].copy_from_slice(&0.5f64.to_be_bytes());
        if finished {
            b[0x104..0x108].copy_from_slice(&(ends(100) as u32).to_be_bytes());
            b[0x116..0x11A].copy_from_slice(&100u32.to_be_bytes());
        }
        for i in 0..100u32 {
            // Kind, length, time in ms, first and last wavelength and step in twentieths of a nm.
            b.extend([67u16.to_le_bytes(), 64u16.to_le_bytes()].concat());
            b.extend((i * 400).to_le_bytes());
            b.extend([4000u16, 4800, 40].iter().flat_map(|v| v.to_le_bytes()));
            b.extend([0; 8]);
            (0..21).for_each(|j| b.extend((if j == 0 { 10 * i as i16 } else { 2 }).to_le_bytes()));
        }
        b
    };
    let whole = open("DAD1.UV", &make(true), json!({})).unwrap();
    let mut cut = make(false);
    // In the middle of the last spectrum.
    cut.truncate(cut.len() - 30);
    let r = open("DAD1.UV", &cut, json!({})).unwrap();
    assert_eq!((whole.spectra.unwrap().times, r.spectra.as_ref().unwrap().times), (100, 99));
    assert!(r.notes[0].contains("never finished") && r.notes[0].contains("All 99"), "{:?}", r.notes);
    // The strongest is the last, 240 nm, taken together with 238: (500 + 38) / 2 and (500 + 40) / 2.
    assert_eq!((r.signals[0].band.unwrap().nm, r.signals[0].values[50]), (240.0, 269.5));
    endures("DAD1.UV", &cut);
}

/// A German Excel turns 5.01 into a day in January. The table goes on after such a cell.
#[test]
fn a_cell_that_became_a_date_costs_one_point_and_not_the_run() {
    for column in [0, 1] {
        let text = format!("Time (min);Signal (mAU)\n{}", lines(|i| {
            let mut c = [format!("{:.5}", i as f64 / 60.0), format!("{:.4}", known(i))];
            if i == 1000 {
                c[column] = "05. Jan".into();
            }
            c.join(";")
        }));
        let r = is_known("a date", text.as_bytes(), 0, "Signal", "mAU");
        let g = &r.signals[0].gaps;
        assert!(g.len() == 1 && (g[0][0] - 999.0 / 60.0).abs() < 1e-4 && (g[0][1] - 1001.0 / 60.0).abs() < 1e-4, "{g:?}");
    }
}

/// Times printed with too few digits come in steps of 0.003 and 0.004 min. The pace is neither, and a
/// break in the run must be filled at the true one, or every point after it lands beside its place.
#[test]
fn a_break_in_a_run_with_rounded_times_leaves_every_value_alone() {
    let pace = 0.0036667;
    let text = lines(|i| if (500..568).contains(&i) { String::new() } else { format!("{:.3},{:.4}", i as f64 * pace, if i == 900 { 1500.0 } else { i as f64 / 100.0 }) });
    let r = open("rounded.csv", format!("Time (min),mV\n{text}").as_bytes(), json!({})).unwrap();
    let s = &r.signals[0];
    assert_eq!((s.values.len(), s.gaps.len()), (1201, 1), "{:?}", s.gaps);
    // One point as high as this has no width, so any drawing anew would cut it down.
    assert_eq!((s.values[900], s.values[899], s.values[1200]), (1500.0, 8.99, 12.0));
    close(s.step_min, pace, 1e-6);
}

/// OpenChrom's own CSV: milliseconds, minutes, a retention index that is mostly 0, then the signal.
#[test]
fn a_table_from_openchrom_opens_on_its_signal_and_not_on_the_retention_index() {
    let table = |heads: &str, more: &dyn Fn(usize) -> String| format!("RT(milliseconds),RT(minutes) - NOT USED BY IMPORT,RI,{heads}\r\n{}", (0..1201).map(|i| format!("{},{},0.0,{}\r\n", i * 1000, i as f64 / 60.0, more(i))).collect::<String>());
    for (heads, name) in [("1", "Signal"), ("300", "Signal"), ("TIC", "TIC")] {
        let r = is_known(heads, table(heads, &|i| known(i).to_string()).as_bytes(), 0, name, "units");
        assert_eq!((r.signals.len(), r.format.as_str(), r.notes.len()), (1, "OpenChrom text", 0), "{:?}", r.notes);
    }
    // One column for every mass. As wavelengths they would be nonsense, so they are only added up.
    let heads: Vec<String> = (200..240).map(|m| m.to_string()).collect();
    let r = is_known("masses", table(&heads.join(","), &|i| vec![(known(i) / 40.0).to_string(); 40].join(",")).as_bytes(), 0, "Signal", "units");
    assert!(r.signals.len() == 1 && r.spectra.is_none() && r.notes.iter().any(|n| n.contains("40 columns") && n.contains("from 200 to 239")), "{:?}", r.notes);
}

/// A file we cannot read is not a broken one, and people throw broken files away.
#[test]
fn a_refusal_names_the_file_and_calls_nothing_damaged_that_is_whole() {
    let text = |s: String| s.into_bytes();
    let head = |at: usize, s: &[u8]| { let mut b = vec![0u8; 700]; b[at..at + s.len()].copy_from_slice(s); b };
    let ch = include_bytes!("fixtures/chemstation/DAD1A.ch");
    let at = 512 * (u32::from_be_bytes(ch[0x108..0x10C].try_into().unwrap()) as usize - 1);
    let asc = include_str!("fixtures/ezchrom.asc");
    let first = asc.lines().position(|l| l.trim().parse::<f64>().is_ok()).unwrap();
    for (what, b, says) in [
        ("a run of no length", [&ch[..at], &[0, 0], &ch[at + 2..]].concat(), "holds no points"), ("an AIA file of nothing", cdf(0, &[], &[("ordinate_values", "mAU", vec![]), ("raw_data_retention", "", vec![])]), "Export the run again"),
        ("flat channels", asc.lines().enumerate().map(|(i, l)| format!("{}\r\n", if i < first { l } else { "5" })).collect::<String>().into_bytes(), "one flat line"),
        ("times that go back", text(format!("Time (min),mV\n{}", lines(|i| format!("{:.4},{i}", if i > 600 { i as f64 / 90.0 } else { i as f64 / 60.0 })))), "go"),
        ("few rows", text(format!("Time (min),mV\n{}", (0..25).map(|i| format!("{i},5\n")).collect::<String>())), "too few for a trace"),
        ("peaks as OpenChrom lists them", text(format!("RT(milliseconds)',RT(minutes) NOT USED BY IMPORT',RI'\r\n{}", (0..10).map(|i| format!("{},,6.{i}\r\n", 331_200 + 70_000 * i)).collect::<String>())), "too few for a trace"),
        ("files nobody here can read", pack(&[("w/a.wiff".into(), b"x".to_vec()), ("w/a.wiff.scan".into(), b"x".to_vec())], true).unwrap(), "a.wiff and a.wiff.scan"),
        ("headings alone", text("time,mz,intensity\r\n".into()), "no numbers"),
        ("names of compounds", text(format!("Chromatogram Name,Target,Retention Time\n{}", (0..12).map(|i| format!("a,Alanine,{}.5\n", i)).collect::<String>())), "table of peaks"),
        ("Hitachi", head(0, b"\x09\0D7000DAD\0\x01"), "Hitachi"), ("AKTA start", [&[0; 0x26][..], b"00000000000002002131Result05", &[0; 90]].concat(), "KTA start"),
        ("its list", head(0, b"GEHCELLC"), "list of results"), ("TotalChrom", head(0, b"PENX\0\0\0\x01"), "TotalChrom"), ("Saturn", head(0, b"\x1C\0\x09\x03\0\0\x28\0SATURNWS"), "Saturn"),
        ("Agilent masses", head(0, b"\x012\0\0\x11GC / MS Data File\0"), "mass spectra"), ("rar", head(0, b"Rar!\x1A\x07\x01\0"), "Unpack"), ("7z", head(0, b"7z\xBC\xAF\x27\x1C"), "Unpack"), ("gzip", head(0, &[0x1F, 0x8B, 8, 0]), "Unpack"),
        ("GAML", text(format!("<?xml version=\"1.0\"?>\n<GAML version=\"1.00\">{}", "<x/>".repeat(200))), "GAML"), ("mzXML", text(format!("<?xml version=\"1.0\"?><mzXML xmlns=\"a\">{}", "<x/>".repeat(200))), "mzXML"),
        ("mzML without a trace", text(format!("<?xml version=\"1.0\"?><mzML id=\"a\"><run id=\"b\">{}</run></mzML>", "<x/>".repeat(200))), "no chromatogram"),
        ("Allotrope", text(format!("{{\"$asm.manifest\":\"http://purl.allotrope.org/manifests/x\",\"peak area\":[{}1]}}", "1,".repeat(300))), "Allotrope"), ("an older Clarity", head(0, &[0x5A, 0xA5, 0, 2]), "Clarity"),
        ("masses in a folder", pack(&[("a.D/data.ms".into(), b"x".to_vec()), ("a.D/acqmeth.txt".into(), b"x".to_vec())], true).unwrap(), "only mass spectra"),
    ] {
        let e = open("a", &b, json!({})).err().unwrap_or_else(|| panic!("{what} opened"));
        assert!(e.contains(says) && !e.contains("damaged"), "{what}: {e}");
    }
    // Cut short in the middle is another matter.
    for (name, b) in [("a.prm", clarity(1)), ("a.zip", pack(&[("a.D/DAD1A.ch".into(), include_bytes!("fixtures/chemstation/DAD1A.ch").to_vec())], true).unwrap()), ("a.ch", include_bytes!("fixtures/chemstation/DAD1A.ch").to_vec())] {
        assert!(open(name, &b[..b.len() / 2], json!({})).unwrap_err().contains("damaged"), "{name}");
    }
}

// mzML ------------------------------------------------------------------------------------------

fn base64(b: &[u8]) -> String {
    let letters: Vec<char> = ('A'..='Z').chain('a'..='z').chain('0'..='9').chain(['+', '/']).collect();
    b.chunks(3).map(|c| {
        let n = c.iter().fold(0u32, |n, v| n << 8 | *v as u32) << (8 * (3 - c.len()));
        (0..4).map(|i| if i > c.len() { '=' } else { letters[(n >> (18 - 6 * i)) as usize & 63] }).collect::<String>()
    }).collect()
}

/// One array as msconvert writes it. `how` is the numbers, then the packing.
fn array(v: &[f64], how: (&str, &str), what: &str) -> String {
    let raw: Vec<u8> = v.iter().flat_map(|v| match how.0 { "MS:1000523" => v.to_le_bytes().to_vec(), "MS:1000521" => (*v as f32).to_le_bytes().to_vec(), "MS:1000522" => (*v as i64).to_le_bytes().to_vec(), _ => (*v as i32).to_le_bytes().to_vec() }).collect();
    let packed = if how.1 == "MS:1000574" { miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6) } else { raw };
    format!("<binaryDataArray encodedLength=\"0\"><cvParam accession=\"{}\"/><cvParam accession=\"{}\"/><cvParam {what}/><binary>{}</binary></binaryDataArray>", how.0, how.1, base64(&packed))
}
const MINUTES: &str = "accession=\"MS:1000595\" unitAccession=\"UO:0000031\"";
const SECONDS: &str = "accession=\"MS:1000595\" unitAccession=\"UO:0000010\"";
const COUNTS: &str = "accession=\"MS:1000515\" unitName=\"number of detector counts\"";
fn chromatogram(id: &str, kind: &str, arrays: &[String]) -> String {
    format!("<chromatogram index=\"0\" id=\"{id}\" defaultArrayLength=\"1201\"><cvParam accession=\"{kind}\"/><binaryDataArrayList count=\"2\">{}</binaryDataArrayList></chromatogram>", arrays.concat())
}
fn mzml(spectra: &str, traces: &[String]) -> Vec<u8> {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<indexedmzML><mzML id=\"a\"><referenceableParamGroupList count=\"1\"><referenceableParamGroup id=\"scan\"><cvParam accession=\"MS:1000511\" value=\"1\"/></referenceableParamGroup></referenceableParamGroupList><sampleList count=\"1\"><sample id=\"s\" name=\"Tablet &amp; 3\"/></sampleList><run id=\"r\" startTimeStamp=\"2026-12-24T10:00:00Z\">{spectra}<chromatogramList count=\"9\">{}</chromatogramList></run></mzML></indexedmzML>", traces.concat()).into_bytes()
}

#[test]
fn the_chromatograms_of_an_mzml_file_open_and_the_rest_is_named() {
    let (t, y): (Vec<f64>, Vec<f64>) = (0..1201).map(|i| (i as f64 / 60.0, known(i))).unzip();
    let late: Vec<f64> = t.iter().map(|t| t * 60.0).collect();
    let (wide, small, zip, none) = ("MS:1000523", "MS:1000521", "MS:1000574", "MS:1000576");
    let b = mzml("<spectrumList count=\"7\"></spectrumList>", &[
        chromatogram("TIC", "MS:1000235", &[array(&t, (wide, zip), MINUTES), array(&y, (small, zip), COUNTS)]),
        chromatogram("SRM SIC Q1=269.0 Q3=195.9 start=0.1 end=4", "MS:1001473", &[array(&t, (wide, none), MINUTES), array(&y, ("MS:1000519", none), COUNTS)]),
        chromatogram("Pump A", "MS:1003019", &[array(&t, (wide, none), MINUTES), array(&y, (wide, none), COUNTS)]),
        chromatogram("odd", "MS:1000627", &[array(&t, (wide, "MS:1003088"), MINUTES), array(&y, (wide, none), COUNTS)]),
        chromatogram("DAD 254 nm", "MS:1000812", &[array(&late, (wide, zip), SECONDS), array(&y, (wide, zip), "accession=\"MS:1000515\" unitName=\"absorbance unit\"")]),
    ]);
    // The detector comes first, wherever it stands in the file.
    let r = is_known("mzML", &b, 0, "DAD 254 nm", "AU");
    is_known("its ions", &b, 1, "TIC", "counts");
    assert_eq!((r.format.as_str(), r.sample.as_str(), r.acquired.as_str(), r.signals.len()), ("mzML", "Tablet & 3", "2026-12-24T10:00:00Z", 3));
    assert_eq!(r.signals[2].name, "SRM SIC Q1=269.0 Q3=195.9");
    assert!(r.signals[2].values.iter().enumerate().all(|(i, v)| *v == known(i).trunc()));
    let notes = r.notes.join(" ");
    assert!(notes.contains("7 spectra") && notes.contains("Pump A") && notes.contains("odd is compressed in a way"), "{notes}");
    endures("a.mzML", &b);
    // Scans that keep no even pace are drawn again, and that is said.
    let odd: Vec<f64> = t.iter().map(|t| t + 0.3 * (t * 0.7).sin()).collect();
    let r = open("a.mzML", &mzml("", &[chromatogram("TIC", "MS:1000235", &[array(&odd, (wide, zip), MINUTES), array(&y, (wide, zip), COUNTS)])]), json!({})).unwrap();
    assert!(r.notes[0].contains("uneven times") && r.notes[0].contains("TIC"), "{:?}", r.notes);
    // An array that says it is short unpacks to no more than that.
    let bomb = String::from_utf8(b).unwrap().replace("defaultArrayLength=\"1201\"", "defaultArrayLength=\"40\"");
    assert!(open("a.mzML", bomb.as_bytes(), json!({})).unwrap_err().contains("does not unpack"));
    let vast = bomb.replace("defaultArrayLength=\"40\"", "defaultArrayLength=\"99999999999999\"");
    assert!(open("a.mzML", vast.as_bytes(), json!({})).is_err());
}

/// One whole number in half bytes, as MS-Numpress writes it.
fn halves(v: u32) -> Vec<u8> {
    let (zeros, ones) = (v.leading_zeros() / 4, v.leading_ones().min(31) / 4);
    let (head, out) = if ones > 0 { (ones + 8, ones) } else { (zeros, zeros) };
    std::iter::once(head as u8).chain((0..8 - out).map(|i| (v >> (4 * i) & 15) as u8)).collect()
}
fn bytes(h: Vec<u8>) -> Vec<u8> {
    h.chunks(2).map(|c| c[0] << 4 | c.get(1).unwrap_or(&0)).collect()
}

#[test]
fn numbers_packed_by_numpress_unpack() {
    // Worked out by hand: 5 is 7 zeros and a 5, 0 is 8 zeros, minus 2 is 7 ones and an e.
    assert_eq!((halves(5), halves(0), halves(-2i32 as u32), halves(0x8000_0001)), (vec![7, 5], vec![8], vec![15, 14], vec![0, 1, 0, 0, 0, 0, 0, 0, 8]));
    // What packs this way counts ions, and there are none below zero.
    let ions = |i: usize| known(i).max(0.0);
    let (scale, high) = (60_000.0f64, 1000.0f64);
    let t: Vec<i64> = (0..1201).map(|i| i as i64 * 1000).collect();
    let mut line = [scale.to_be_bytes().to_vec(), (t[0] as u32).to_le_bytes().to_vec(), (t[1] as u32).to_le_bytes().to_vec()].concat();
    line.extend(bytes((2..t.len()).flat_map(|i| halves((t[i] - 2 * t[i - 1] + t[i - 2]) as i32 as u32)).collect()));
    let whole = bytes((0..1201).flat_map(|i| halves(ions(i).round() as u32)).collect());
    let log = [high.to_be_bytes().to_vec(), (0..1201).flat_map(|i| (((ions(i) + 1.0).ln() * high).round() as u16).to_le_bytes()).collect()].concat();
    let packed = |b: &[u8], way: &str, what: &str| format!("<binaryDataArray><cvParam accession=\"MS:1000523\"/><cvParam accession=\"{way}\"/><cvParam {what}/><binary>{}</binary></binaryDataArray>", base64(b));
    let zip = |b: &[u8]| miniz_oxide::deflate::compress_to_vec_zlib(b, 6);
    let file = |time: String, level: String| mzml("", &[chromatogram("TIC", "MS:1000235", &[time, level])]);
    for (time, level, off) in [
        (packed(&line, "MS:1002312", MINUTES), packed(&whole, "MS:1002313", COUNTS), 0.5),
        (packed(&zip(&line), "MS:1002746", MINUTES), packed(&zip(&whole), "MS:1002747", COUNTS), 0.5),
        (packed(&line, "MS:1002312", MINUTES), packed(&log, "MS:1002314", COUNTS), 0.2),
        (packed(&zip(&line), "MS:1002746", MINUTES), packed(&zip(&log), "MS:1002748", COUNTS), 0.2),
    ] {
        let b = file(time, level);
        let r = open("a.mzML", &b, json!({})).unwrap();
        let s = &r.signals[0];
        assert_eq!(s.values.len(), 1201);
        assert!((s.start_min.abs() < 1e-12) && (s.step_min - 1.0 / 60.0).abs() < 1e-12, "{} {}", s.start_min, s.step_min);
        assert!(s.values.iter().enumerate().all(|(i, v)| (v - ions(i)).abs() <= off + ions(i) * 6e-4));
        endures("a.mzML", &b);
    }
    // Cut short, with a scale that is no number, or with more in it than the file says.
    let refused = |time: String, level: String| assert!(open("a.mzML", &file(time, level), json!({})).unwrap_err().contains("as many numbers as it says"));
    for bad in [&line[..line.len() / 2], &line[..7], &[&[0u8; 8], &line[8..]].concat()[..], &[&line[..], &[0x88]].concat()[..]] {
        refused(packed(bad, "MS:1002312", MINUTES), packed(&whole, "MS:1002313", COUNTS));
    }
    for (more, way) in [([&whole[..], &[0x88]].concat(), "MS:1002313"), ([&log[..], &[0, 0]].concat(), "MS:1002314")] {
        refused(packed(&line, "MS:1002312", MINUTES), packed(&more, way, COUNTS));
    }
}

#[test]
fn what_an_mzml_file_says_in_a_comment_is_no_trace() {
    let (t, y): (Vec<f64>, Vec<f64>) = (0..1201).map(|i| (i as f64 / 60.0, known(i))).unzip();
    let how = ("MS:1000523", "MS:1000576");
    let base = mzml("", &[chromatogram("UV", "MS:1000812", &[array(&t, how, MINUTES), array(&y, how, COUNTS)])]);
    let text = String::from_utf8(base).unwrap();
    let from = text.find("<chromatogram ").unwrap();
    let to = text.find("</chromatogram>").unwrap() + "</chromatogram>".len();
    let fake = text[from..to].replace("\"UV\"", "\"Fake\"");
    let b = format!("{}<!-- {fake} -->{}", &text[..from], &text[from..]);
    let r = is_known("a comment", b.as_bytes(), 0, "UV", "counts");
    assert_eq!(r.signals.len(), 1);
    // The name of a unit does when its number is missing.
    let named = text.replace("unitAccession=\"UO:0000031\"", "unitName='minute'");
    assert!(named != text);
    is_known("a unit by name", named.as_bytes(), 0, "UV", "counts");
}

#[test]
fn an_mzml_file_without_chromatograms_gives_the_sum_of_its_scans() {
    let scans: String = (0..1201).map(|i| {
        let scan = |level: &str, y: f64| format!("<spectrum id=\"{i}\">{level}<cvParam accession=\"MS:1000285\" value=\"{y}\"/><scanList><scan><cvParam accession=\"MS:1000016\" value=\"{}\" unitAccession=\"UO:0000010\"/></scan></scanList></spectrum>", i as f64);
        scan("<referenceableParamGroupRef ref=\"scan\"/>", known(i)) + &if i % 3 == 0 { scan("<cvParam accession=\"MS:1000511\" value=\"2\"/>", 5e6) } else { String::new() }
    }).collect();
    let r = is_known("scans", &mzml(&format!("<spectrumList count=\"1602\">{scans}</spectrumList>"), &[]), 0, "TIC", "counts");
    assert!(r.notes[0].contains("put together from its spectra"));
}

// Excel workbooks -------------------------------------------------------------------------------

/// One cell: its type, its style and what stands in it.
fn cell(at: &str, kind: &str, style: usize, holds: &str) -> String {
    if kind == "inlineStr" { format!("<c r=\"{at}\" t=\"{kind}\"><is><t>{holds}</t></is></c>") } else { format!("<c r=\"{at}\" s=\"{style}\" t=\"{kind}\"><v>{holds}</v></c>") }
}

fn row(i: usize, cells: &[String]) -> String {
    format!("<row r=\"{i}\">{}</row>", cells.concat())
}

/// A workbook as Excel lays it out. Styles: 0 a number, 1 a clock, 2 a day, 3 a clock of its own kind.
fn workbook(sheets: &[(&str, &str, String)], strings: &[&str]) -> Vec<u8> {
    let of = |f: &dyn Fn(usize, &(&str, &str, String)) -> String| sheets.iter().enumerate().map(|(i, s)| f(i + 1, s)).collect::<String>();
    let mut parts: Vec<(String, Vec<u8>)> = vec![
        ("xl/workbook.xml".into(), format!("<?xml version=\"1.0\"?><workbook><sheets>{}</sheets></workbook>", of(&|i, s| format!("<sheet name=\"{}\" sheetId=\"{i}\" state=\"{}\" r:id=\"rId{i}\"/>", s.0, s.1))).into()),
        ("xl/_rels/workbook.xml.rels".into(), format!("<Relationships>{}</Relationships>", of(&|i, _| format!("<Relationship Id=\"rId{i}\" Type=\"worksheet\" Target=\"worksheets/sheet{i}.xml\"/>"))).into()),
        ("xl/styles.xml".into(), "<styleSheet><numFmts><numFmt numFmtId=\"170\" formatCode=\"[h]:mm:ss.000;@\"/></numFmts><cellStyleXfs><xf numFmtId=\"14\"/></cellStyleXfs><cellXfs><xf numFmtId=\"0\"/><xf numFmtId=\"21\"/><xf numFmtId=\"14\"/><xf numFmtId=\"170\"/></cellXfs></styleSheet>".into()),
        ("xl/sharedStrings.xml".into(), format!("<sst>{}</sst>", strings.iter().map(|s| format!("<si>{s}</si>")).collect::<String>()).into()),
    ];
    parts.extend(sheets.iter().enumerate().map(|(i, s)| (format!("xl/worksheets/sheet{}.xml", i + 1), format!("<worksheet><sheetData>{}</sheetData></worksheet>", s.2).into())));
    pack(&parts, true).unwrap()
}

/// The known run as rows of a sheet, below a row with the headings.
fn sheet(head: [&str; 2], line: impl Fn(usize) -> [String; 2]) -> String {
    row(1, &[cell("B1", "inlineStr", 0, head[0]), cell("D1", "inlineStr", 0, head[1])]) + &(0..1201).map(|i| row(i + 2, &line(i))).collect::<String>()
}

#[test]
fn an_excel_sheet_reads_like_the_text_saved_from_it() {
    let at = |i: usize| i as f64 / 60.0;
    let numbers = |i: usize| [cell(&format!("B{}", i + 2), "n", 0, &format!("{:e}", at(i))), cell(&format!("D{}", i + 2), "", 0, &format!("{}", known(i)))];
    let plain = sheet(["Time (min)", "UV &amp; 254 nm (mAU)"], numbers);
    let r = is_known("numbers", &workbook(&[("Sheet1", "visible", plain.clone())], &[]), 0, "UV & 254 nm", "mAU");
    assert_eq!((r.format.as_str(), r.notes.len()), ("Excel workbook", 0), "{:?}", r.notes);
    // Headings among the shared words, in pieces, with a hint how to say them.
    let words = ["not this", "<r><t>Time</t></r><r><t xml:space=\"preserve\"> (min)</t></r>", "<t>FID (pA)</t><rPh><t>efu ai di</t></rPh>"];
    let shared = row(1, &[cell("B1", "s", 0, "1"), cell("D1", "s", 0, "2")]) + &(0..1201).map(|i| row(i + 2, &numbers(i))).collect::<String>();
    is_known("shared words", &workbook(&[("a", "visible", shared)], &words), 0, "FID", "pA");
    // A clock is a share of a day. As a plain number, 6 min would read 0.0042.
    for style in [1, 3] {
        let clock = sheet(["Time", "FID (pA)"], |i| [cell(&format!("B{}", i + 2), "", style, &format!("{}", at(i) / 1440.0)), cell(&format!("D{}", i + 2), "", 0, &format!("{}", known(i)))]);
        is_known("a clock", &workbook(&[("a", "visible", clock)], &[]), 0, "FID", "pA");
    }
    // Excel took one value for a day in January. That costs one point, and is said.
    let dated = sheet(["Time (min)", "FID (pA)"], |i| if i == 1000 { [numbers(i)[0].clone(), cell("D1002", "", 2, "46027")] } else { numbers(i) });
    let r = is_known("a date", &workbook(&[("a", "visible", dated)], &[]), 0, "FID", "pA");
    assert_eq!(r.signals[0].gaps.len(), 1);
}

#[test]
fn a_formula_without_its_result_is_named_and_not_bridged() {
    let numbers = |i: usize| [cell(&format!("B{}", i + 2), "", 0, &format!("{}", i as f64 / 60.0)), cell(&format!("D{}", i + 2), "", 0, &format!("{}", known(i)))];
    let with = |formula: &str| workbook(&[("a", "visible", sheet(["Time (min)", "FID (pA)"], |i| if i == 360 { [numbers(i)[0].clone(), format!("<c r=\"D362\"><f>D361*1</f>{formula}</c>")] } else { numbers(i) }))], &[]);
    is_known("its result is there", &with(&format!("<v>{}</v>", known(360))), 0, "FID", "pA");
    for none in ["", "<v></v>", "<v/>"] {
        let e = open("a.xlsx", &with(none), json!({})).unwrap_err();
        assert!(e.contains("cell D362") && e.contains("save it"), "{e}");
    }
    // Beside the trace it does no harm.
    let beside = sheet(["Time (min)", "FID (pA)"], numbers) + "<row r=\"1300\"><c r=\"H1300\"><f>SUM(D2:D9)</f></c></row>";
    is_known("a sum below", &workbook(&[("a", "visible", beside)], &[]), 0, "FID", "pA");
}

#[test]
fn words_of_a_workbook_may_be_written_in_every_way_xml_has() {
    let numbers = |i: usize| [cell(&format!("B{}", i + 2), "", 0, &format!("{}", i as f64 / 60.0)), cell(&format!("D{}", i + 2), "", 0, &format!("{}", known(i)))];
    let r = is_known("words", &workbook(&[("a", "visible", sheet(["<![CDATA[Time (min)]]>", "UV<!-- not this --> (&#181;AU)"], numbers))], &[]), 0, "UV", "\u{b5}AU");
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    // Two parts of one name: nobody can say which of them is meant.
    let part = |n: &str| (n.to_string(), b"<x/>".to_vec());
    let e = open("a.xlsx", &pack(&[part("xl/workbook.xml"), part("xl/worksheets/sheet1.xml"), part("xl/worksheets/Sheet1.xml")], true).unwrap(), json!({})).unwrap_err();
    assert!(e.contains("twice"), "{e}");
}

#[test]
fn every_sheet_with_a_trace_is_a_run_and_hidden_ones_stay_hidden() {
    let run = |up: f64| sheet(["Time (min)", "mV"], move |i| [cell(&format!("B{}", i + 2), "", 0, &format!("{}", i as f64 / 60.0)), cell(&format!("D{}", i + 2), "", 0, &format!("{}", known(i) + up))]);
    let about = row(1, &[cell("A1", "inlineStr", 0, "Notes")]) + &row(2, &[cell("A2", "inlineStr", 0, "Column 4.6 x 150")]);
    let b = workbook(&[("About", "visible", about.clone()), ("Blank", "visible", run(1.0)), ("Old", "hidden", run(2.0)), ("Std 1", "visible", run(3.0))], &[]);
    let list = Engine::default().call("inside", json!({}), &b).unwrap();
    assert_eq!(list["injections"].as_array().unwrap().iter().map(|x| (x["name"].as_str().unwrap(), x["empty"] == true)).collect::<Vec<_>>(), [("About", true), ("Blank", false), ("Std 1", false)]);
    let e = open("a.xlsx", &b, json!({})).unwrap_err();
    assert!(e.contains("Std 1"), "{e}");
    let r = open("a.xlsx", &b, json!({ "injection": 3 })).unwrap();
    assert_eq!((r.sample.as_str(), r.injection), ("Std 1", Some(3)));
    assert!(r.notes.iter().any(|n| n.contains("hidden") && n.contains("Old")), "{:?}", r.notes);
    close(r.signals[0].values[360], known(360) + 3.0, 1e-9);
    // Some programs leave out where a cell stands. It follows the one before, which may be empty.
    let bare: String = (0..1201).map(|i| format!("<row><c><v>{}</v></c><c/><c><v>{}</v></c></row>", i as f64 / 60.0, known(i))).collect();
    let b = workbook(&[("Trace", "visible", format!("<row><c t=\"inlineStr\"><is><t>Time (min)</t></is></c><c/><c t=\"inlineStr\"><is><t>Signal (mV)</t></is></c></row>{bare}"))], &[]);
    is_known("cells without a place", &b, 0, "Signal", "mV");
    // Only one sheet holds a trace: no question to ask.
    let one = workbook(&[("About", "visible", about.clone()), ("Trace", "visible", run(0.0))], &[]);
    is_known("one of two", &one, 0, "Signal", "mV");
    let e = open("a.xlsx", &workbook(&[("About", "visible", about.clone()), ("More", "visible", about.clone())], &[]), json!({})).unwrap_err();
    assert!(e.contains("none of the 2 sheets"), "{e}");
    let e = open("a.xlsx", &workbook(&[("About", "visible", about)], &[]), json!({})).unwrap_err();
    assert!(!e.contains("damaged"), "{e}");
}

#[test]
fn other_and_broken_workbooks_get_an_answer() {
    let zip = |names: &[&str]| pack(&names.iter().map(|n| (n.to_string(), b"<x/>".to_vec())).collect::<Vec<_>>(), true).unwrap();
    for (names, says) in [(vec!["xl/workbook.bin", "xl/styles.bin"], ".xlsb"), (vec!["mimetype", "content.xml"], "OpenDocument"), (vec!["xl/workbook.xml"], "no sheet")] {
        let e = open("a", &zip(&names), json!({})).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
    // A cell far outside the sheet must not make a line of a billion gaps.
    let e = open("a.xlsx", &workbook(&[("a", "visible", row(1, &[cell("ZZZZ1", "", 0, "1")]))], &[]), json!({})).unwrap_err();
    assert!(e.contains("outside its sheet"), "{e}");
    let small = workbook(&[("a", "visible", sheet(["Time (min)", "mV"], |i| [cell(&format!("B{}", i + 2), "", 0, &i.to_string()), cell(&format!("D{}", i + 2), "s", 0, &i.to_string())])), ("b", "visible", "<row><c><v>1</v>".into())], &["<t>7</t>"]);
    endures("a.xlsx", &small);
}

/// Two run folders packed together are two samples, not one run with the traces of both.
#[test]
fn an_archive_of_run_folders_keeps_the_samples_apart() {
    let ch = include_bytes!("fixtures/chemstation/DAD1A.ch").to_vec();
    let part = |n: &str, b: &[u8]| (n.to_string(), b.to_vec());
    let day = pack(&[part("day/b_2.D/DAD1A.ch", &ch), part("day/b_2.D/RUN.LOG", b"x"), part("day/a_1.D/DAD1A.ch", &ch), part("__MACOSX/day/a_1.D/._DAD1A.ch", b"shadow")], true).unwrap();
    let list = Engine::default().call("inside", json!({}), &day).unwrap();
    assert_eq!(list["injections"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect::<Vec<_>>(), ["a_1.D", "b_2.D"]);
    assert!(open("day.zip", &day, json!({})).unwrap_err().contains("holds 2 injections"));
    let r = open("day.zip", &day, json!({ "injection": 2 })).unwrap();
    assert_eq!((r.signals.len(), r.format.as_str()), (1, "Agilent ChemStation"));
    // One folder, with what a Mac leaves beside every file.
    let one = pack(&[part("a_1.D/DAD1A.ch", &ch), part("__MACOSX/a_1.D/._DAD1A.ch", b"shadow")], true).unwrap();
    assert_eq!(open("one.zip", &one, json!({})).unwrap().signals.len(), 1);
    for (names, says) in [(vec!["w/a.csv", "w/b.csv", "w/c.pdf"], "2 files that may be runs"), (vec!["a.cdf"], "open the file inside"), (vec!["a.pdb", "b.doc"], "no run in this archive")] {
        let e = open("a.zip", &pack(&names.iter().map(|n| part(n, b"x")).collect::<Vec<_>>(), true).unwrap(), json!({})).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
}

// Clarity ----------------------------------------------------------------------------------------

/// Text as Clarity stores it: a mark, a length that grows when it has to, then two bytes a letter.
fn said(s: &str) -> Vec<u8> {
    let wide: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let n = wide.len() / 2;
    let len = if n < 0xFF { vec![n as u8] } else { [&[0xFF][..], &(n as u16).to_le_bytes()].concat() };
    [&b"\xFF\xFE\xFF"[..], &len, &wide].concat()
}

/// Points packed as gzip packs them, here without making them any smaller.
fn gz(v: &[f32]) -> Vec<u8> {
    let raw: Vec<u8> = v.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 10];
    for (i, c) in raw.chunks(60_000).enumerate() {
        out.push(((i + 1) * 60_000 >= raw.len()) as u8);
        out.extend((c.len() as u16).to_le_bytes());
        out.extend((!(c.len() as u16)).to_le_bytes());
        out.extend(c);
    }
    let crc = !raw.iter().fold(!0u32, |n, b| (0..8).fold(n ^ *b as u32, |n, _| if n & 1 == 1 { n >> 1 ^ 0xEDB8_8320 } else { n >> 1 }));
    out.extend(crc.to_le_bytes());
    out.extend((raw.len() as u32).to_le_bytes());
    out
}

enum Leaf<'a> { Whole(i32), Number(f64), Text(&'a str), Points(&'a [f32]) }
use Leaf::*;

fn branch(name: &str, inside: &[Vec<u8>], values: &[(&str, Leaf)]) -> Vec<u8> {
    let mut out = [said(name), (inside.len() as u32).to_le_bytes().into(), (values.len() as u32).to_le_bytes().into(), inside.concat()].concat();
    for (name, v) in values {
        out.push(name.len() as u8);
        out.extend(name.as_bytes());
        let (kind, body) = match v {
            Whole(v) => (1, v.to_le_bytes().to_vec()), Number(v) => (2, v.to_le_bytes().to_vec()), Text(v) => (3, said(v)),
            Points(v) => { let z = gz(v); (5, [&(z.len() as u32).to_le_bytes()[..], &z].concat()) }
        };
        out.push(kind);
        out.extend(body);
    }
    out
}

/// A Clarity file with the known run on a diode array detector at 254 nm, and a converter beside it.
fn clarity(step: i32) -> Vec<u8> {
    let (run, other): (Vec<f32>, Vec<f32>) = ((0..1201).map(|i| known(i) as f32).collect(), (0..601).map(|i| i as f32 / 8.0).collect());
    let spectra: Vec<f32> = (0..1201).flat_map(|i| (0..11).map(move |j| known(i) as f32 * j as f32 / 10.0)).collect();
    let trace = |k: usize, name: &'static str, v: &[f32], per_min: f64| branch(&format!("Detector{k}"), &[], &[("RAWData6", Points(v)), ("RAWSize", Whole(v.len() as i32)), ("DStep", Whole(step)), ("MinTicks", Number(per_min)), ("DetName", Text(name))]);
    let method = format!("&lt;Note&gt;{}&lt;/Note&gt;&lt;Signal&gt;&lt;ID&gt;SigA&lt;/ID&gt;&lt;Wavelength&gt;254&lt;/Wavelength&gt;", "long ".repeat(80));
    let set = |k: usize, name: &'static str| {
        let own = branch("Config 0", &[branch("m_Units", &[], &[("strBaseUnit", Text("V")), ("nCoefToBase", Number(0.001))])], &[("Name", Text(name))]);
        branch(&format!("Detector{k}"), &[branch("NewConfig", &[own], &[("m_sMethodXML", Text(&method))])], &[])
    };
    let mut b = vec![0x5A, 0xA5, 0, 8, 15, 4, 0xEA, 0x47, 9, 59, 18, 0];
    b.resize(256, 0);
    b.extend(branch("Root", &[
        branch("AcquisitionMethodFileInfo", &[], &[("MethodFileName", Text("C:\\Methods\\Purity - #3;   15/04/2026"))]),
        branch("PDA", &[], &[("WaveFrom", Number(200.0)), ("WaveTo", Number(300.0)), ("SampleRate", Number(1.0)), ("SPoints", Whole(11)), ("TPoints", Whole(1201)), ("AbsorbanceMultiplier", Number(1.0)), ("DataFloat", Points(&spectra))]),
        branch("Method", &[branch("Method0", &[branch("Method", &[branch("Instrument", &[set(1, "DAD: Signal A"), set(2, "Colibrick - 1")], &[])], &[])], &[])], &[]),
        branch("Data", &[trace(1, "DAD: Signal A", &run, 60.0), trace(2, "Colibrick - 1", &other, 30.0)], &[("Detectors", Whole(2))]),
    ], &[("Sample", Text("Čaj 1")), ("Analyst", Text("Eva"))]));
    b.extend([0; 40]);
    b
}

#[test]
fn a_clarity_file_opens_with_its_units_wavelengths_and_spectra() {
    let r = is_known("Clarity", &clarity(1), 0, "DAD: Signal A, 254 nm", "mAU");
    assert_eq!((r.format.as_str(), r.sample.as_str(), r.operator.as_str(), r.method.as_str(), r.acquired.as_str()), ("DataApex Clarity", "Čaj 1", "Eva", "Purity - #3", "2026-04-15 18:59:09"));
    let other = &r.signals[1];
    assert_eq!((r.signals.len(), other.name.as_str(), other.units.as_str(), other.values.len(), other.values[600]), (2, "Colibrick - 1", "mV", 601, 75.0));
    close(other.step_min, 1.0 / 30.0, 1e-12);
    let s = isocratic_core::io::clarity::read(&clarity(1)).unwrap().spectra.unwrap();
    assert_eq!((s.times, s.wavelengths, s.nm(5), s.nm(10)), (1201, 11, 250.0, 300.0));
    close(s.row(360)[10] as f64, known(360), 1e-3);
    // Points that stand for several each would come out at the wrong times.
    let e = open("a.prm", &clarity(4), json!({})).unwrap_err();
    assert!(e.contains("thinned out") && e.contains(".cdf"), "{e}");
}

#[test]
fn damaged_clarity_files_get_an_answer() {
    let b = clarity(1);
    endures("a.prm", &b);
    // A branch in a branch in a branch, without end.
    let mut deep = b[..256].to_vec();
    (0..200_000).for_each(|_| deep.extend(b"\xFF\xFE\xFF\x01a\0\x01\0\0\0\0\0\0\0"));
    // A long name in front of a million short ones, which would fill the memory if all were kept.
    let long = "x".repeat(60_000);
    let many = [&b[..256], &branch("Root", &[branch(&long, &vec![branch("", &[], &[]); 1_000_000], &[])], &[])].concat();
    // A kind of value that nobody has seen, as a later Clarity might bring.
    let new = [&b[..256], &branch("Root", &[], &[("a", Whole(1))])[..22], b"\x07", &[0; 40]].concat();
    for (what, b) in [("deep", deep), ("many", many), ("new", new)] {
        let e = open("a.prm", &b, json!({})).unwrap_err();
        assert!(e.contains("does not know") && e.contains("AIA") && !e.contains("damaged"), "{what}: {e}");
    }
    // Two traces that each say they are 400 MB: together that is more than one file may unpack to.
    let huge = |k: usize| branch(&format!("Detector{k}"), &[], &[("RAWData6", Points(&[1.0; 50])), ("RAWSize", Whole(100_000_000)), ("MinTicks", Number(60.0))]);
    let e = open("a.prm", &[&b[..256], &branch("Root", &[branch("Data", &[huge(1), huge(2)], &[("Detectors", Whole(2))])], &[])].concat(), json!({})).unwrap_err();
    assert!(e.contains("100000000 points and has 50") && e.contains("larger than any trace"), "{e}");
    // One bit turned over among the points.
    let mut wrong = b.clone();
    let at = b.windows(10).rposition(|w| w == b"\x08RAWData6\x05").unwrap() + 2000;
    wrong[at] ^= 4;
    let r = open("a.prm", &wrong, json!({})).unwrap();
    assert!(r.signals.len() == 1 && r.notes.iter().any(|n| n.contains("Colibrick - 1") && n.contains("checksum")), "{:?}", r.notes);
}

// AIA files -------------------------------------------------------------------------------------

/// A classic netCDF file of growing variables, with the number of records it claims.
fn cdf(claims: u32, about: &[(&str, &[u8])], vars: &[(&str, &str, Vec<f64>)]) -> Vec<u8> {
    let word = |v: u32| v.to_be_bytes().to_vec();
    let padded = |b: &[u8]| { let mut v = word(b.len() as u32); v.extend(b); v.resize(v.len().next_multiple_of(4), 0); v };
    let mut head = [b"CDF\x01".to_vec(), word(claims), word(10), word(1), padded(b"points"), word(0), word(if about.is_empty() { 0 } else { 12 }), word(about.len() as u32)].concat();
    for (k, v) in about {
        head.extend([padded(k.as_bytes()), word(2), padded(v)].concat());
    }
    head.extend([word(11), word(vars.len() as u32)].concat());
    let own = |unit: &str| if unit.is_empty() { [word(0), word(0)].concat() } else { [word(12), word(1), padded(b"units"), word(2), padded(unit.as_bytes())].concat() };
    let whole = head.len() + vars.iter().map(|(n, u, _)| padded(n.as_bytes()).len() + 8 + own(u).len() + 12).sum::<usize>();
    for (k, (name, unit, _)) in vars.iter().enumerate() {
        head.extend([padded(name.as_bytes()), word(1), word(0), own(unit), word(6), word(8), word((whole + 8 * k) as u32)].concat());
    }
    for i in 0..vars[0].2.len() {
        vars.iter().for_each(|v| head.extend(v.2[i].to_be_bytes()));
    }
    head
}

#[test]
fn an_aia_file_written_as_it_was_measured_has_no_count_of_points() {
    let vars = [("ordinate_values", "mAU", (0..1201).map(known).collect()), ("raw_data_retention", "", (0..1201).map(|i| i as f64).collect())];
    // "µV" in one byte a letter, as Windows programs write it.
    let about: [(&str, &[u8]); 2] = [("detector_name", b"Kanal \xB5"), ("sample_name", b"Tablet")];
    let counted = cdf(1201, &about, &vars);
    for claims in [1201, u32::MAX] {
        let r = is_known("AIA", &cdf(claims, &about, &vars), 0, "Kanal \u{b5}", "mAU");
        assert_eq!(r.sample, "Tablet");
    }
    // A count that is only wrong still means that the end is missing.
    assert!(open("a.cdf", &cdf(1300, &about, &vars), json!({})).unwrap_err().contains("ends too early"));
    endures("a.cdf", &counted);
    endures("a.cdf", &cdf(u32::MAX, &about, &vars));
}

#[test]
fn a_mass_spectrometers_aia_file_opens_on_its_total_ion_current() {
    let time: Vec<f64> = (0..1201).map(|i| i as f64).collect();
    let b = cdf(1201, &[("experiment_title", b"Blank 3")], &[("total_intensity", "Arbitrary Intensity Units", (0..1201).map(known).collect()), ("scan_acquisition_time", "", time.clone())]);
    let r = is_known("ANDI/MS", &b, 0, "TIC", "counts");
    assert!(r.sample == "Blank 3" && r.notes[0].contains("total ion current"), "{:?}", r.notes);
    // The standard's word for "not known" is no time and no signal.
    let b = cdf(1201, &[], &[("total_intensity", "", vec![-9999.0; 1201]), ("scan_acquisition_time", "", time)]);
    assert!(open("a.cdf", &b, json!({})).unwrap_err().contains("without their times"));
}

/// Two missing stretches with one reading between them, on the top of a peak. The straight lines
/// across them add a third to the area, so they have to be named.
#[test]
fn two_missing_stretches_side_by_side_are_both_named() {
    let keep = |t: f64| !(2.92..3.08).contains(&t) || (t - 3.0).abs() < 1e-9;
    let text: String = (0..1800).map(|i| i as f64 / 300.0).filter(|t| keep(*t)).map(|t| format!("{t:.6},{:.4}\n", bell(t))).collect();
    let t = read_table(format!("Time (min),mAU\n{text}").as_bytes(), None).unwrap();
    assert_eq!(t.signals[0].gaps.len(), 2, "{:?}", t.signals[0].gaps);
}

/// A pace that goes up and down smoothly is no rounding, and a peak keeps its area through it.
#[test]
fn a_pace_that_changes_smoothly_changes_no_area() {
    let time = |i: usize| { let x = i as f64; (x + 0.7 * (x * 0.2).sin()) / 300.0 };
    let peak = |t: f64| 100.0 * (-0.5 * ((t - 3.0) / 0.01f64).powi(2)).exp();
    let text: String = (0..1800).map(|i| format!("{:.12},{:.9}\n", time(i), peak(time(i)))).collect();
    let t = read_table(format!("Time (min),mAU\n{text}").as_bytes(), None).unwrap();
    let s = &t.signals[0];
    let area = s.values.iter().sum::<f64>() * s.step_min;
    let want = 100.0 * 0.01 * (2.0 * std::f64::consts::PI).sqrt();
    assert!((area / want - 1.0).abs() < 0.02, "{area} should be {want}");
}
