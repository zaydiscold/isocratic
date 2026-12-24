//! Files as instrument software writes them, made up here so that every number is known.
use isocratic_core::{engine::Engine, io::{masslynx, table::read_table}, model::Run};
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

/// The trace files of a made-up MassLynx run: their list, then one file for each. The layout is the one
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
