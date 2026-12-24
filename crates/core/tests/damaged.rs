//! Files that were cut short, and files made to fill the memory or to keep a reader busy for ever.
//! All of them are made here. Each must be refused at once, in words, and its sound twin must open.
use isocratic_core::io::{chemstation::read_ch, netcdf::read_cdf, ole::Ole, workbook, zip::{pack, Zip}, ReadError};
use std::time::{Duration, Instant};

/// Far more than any of these needs, and far less than for ever.
fn soon<T>(what: &str, work: impl FnOnce() -> T) -> T {
    let from = Instant::now();
    let out = work();
    assert!(from.elapsed() < Duration::from_secs(20), "{what} took {:?}", from.elapsed());
    out
}
fn damaged<T>(r: Result<T, ReadError>, says: &str) {
    match r {
        Err(ReadError::Damaged(m)) => assert!(m.contains(says), "{m}"),
        Err(e) => panic!("another reason: {e}"),
        Ok(_) => panic!("it was read"),
    }
}

// Shimadzu ---------------------------------------------------------------

/// A compound file with one stream "S" in small sectors. `turn` says where its second piece leads.
fn compound(size: u32, turn: u32) -> Vec<u8> {
    const END: u32 = 0xFFFF_FFFE;
    let mut b = vec![0u8; 512];
    b[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    put(30, 9 | 6 << 16);
    // One sector of links, the contents in sector 1, small streams up to any size, their links in sector 2.
    [(44, 1), (48, 1), (56, u32::MAX), (60, 2), (64, 1), (68, END), (76, 0)].into_iter().for_each(|(at, v)| put(at, v));
    (1..109).for_each(|i| put(76 + 4 * i, u32::MAX));
    let sector = |words: &[u32]| (0..128).flat_map(|i| words.get(i).copied().unwrap_or(u32::MAX).to_le_bytes()).collect::<Vec<u8>>();
    let entry = |name: &str, kind: u8, child: u32, start: u32, size: u32| {
        let mut e = vec![0u8; 128];
        name.encode_utf16().enumerate().for_each(|(i, c)| e[2 * i..2 * i + 2].copy_from_slice(&c.to_le_bytes()));
        e[64] = 2 * (name.len() as u8 + 1);
        e[66] = kind;
        for (at, v) in [(68, u32::MAX), (72, u32::MAX), (76, child), (116, start), (120, size)] {
            e[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        e
    };
    b.extend(sector(&[END, END, END, END]));
    b.extend([entry("R", 5, 1, 3, 512), entry("S", 2, u32::MAX, 0, size), vec![0; 256]].concat());
    b.extend(sector(&[1, turn, END]));
    b.extend((0..512).map(|i| i as u8));
    b
}

#[test]
fn a_list_of_pieces_that_runs_in_a_circle_is_refused() {
    let whole = compound(150, 2);
    let bytes: Vec<u8> = (0..150).map(|i| i as u8).collect();
    assert_eq!(Ole::read(&whole).unwrap().stream(&["S"]).unwrap(), bytes);
    // The second piece leads back to the first. A stream of 2 KB is still shorter than the file.
    let circle = compound(2000, 0);
    damaged(soon("a circle", || Ole::read(&circle).unwrap().stream(&["S"])), "circle");
    // One that claims to be longer than its file.
    let long = compound(u32::MAX - 8, 0);
    damaged(soon("a long circle", || Ole::read(&long).unwrap().stream(&["S"])), "missing");
}

// AIA/ANDI ---------------------------------------------------------------

/// Variables by name, each with what is behind it: its shape by number of dimension, kind and place.
fn cdf(records: u32, dims: &[u32], vars: &[(&str, &[u32], u32, u32)], data: &[u8]) -> (Vec<u8>, u32) {
    let be = |v: &[u32]| v.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
    let name = |s: &str| [be(&[s.len() as u32]), s.bytes().chain(std::iter::repeat_n(0, (4 - s.len() % 4) % 4)).collect()].concat();
    let mut b = [b"CDF\x01".to_vec(), be(&[records, 10, dims.len() as u32])].concat();
    for (i, d) in dims.iter().enumerate() {
        b.extend(name(&format!("d{i}")));
        b.extend(be(&[*d]));
    }
    b.extend(be(&[0, 0, 11, vars.len() as u32]));
    let head = b.len() + vars.iter().map(|v| name(v.0).len() + 4 * v.1.len() + 24).sum::<usize>();
    for (n, shape, kind, at) in vars {
        b.extend(name(n));
        b.extend(be(&[shape.len() as u32]));
        b.extend(be(shape));
        b.extend(be(&[0, 0, *kind, 0, head as u32 + at]));
    }
    assert_eq!(b.len(), head);
    b.extend(data);
    (b, head as u32)
}
fn bell(n: usize) -> impl Iterator<Item = f32> {
    (0..n).map(move |i| 100.0 * (-0.5 * ((i as f32 - n as f32 / 2.0) / 5.0).powi(2)).exp())
}

#[test]
fn records_without_a_length_and_variables_on_top_of_each_other_are_refused() {
    let data: Vec<u8> = bell(100).chain([0.5]).flat_map(f32::to_be_bytes).collect();
    let sound: [(&str, &[u32], u32, u32); 2] = [("ordinate_values", &[0], 5, 0), ("actual_sampling_interval", &[], 5, 400)];
    let r = read_cdf(&cdf(0, &[100], &sound, &data).0).unwrap();
    assert_eq!((r.signal.values.len(), r.signal.step_min), (100, 0.5 / 60.0));
    // Four billion records of nothing: the second dimension has no length either.
    let empty: Vec<(&str, &[u32], u32, u32)> = sound.into_iter().chain([("scan", &[1, 1][..], 5, 0)]).collect();
    let b = cdf(0xFFFF_FFF0, &[100, 0], &empty, &data).0;
    damaged(soon("empty records", || read_cdf(&b)), "no length");
    // Two traces in one place. A variable that nobody needs may lie anywhere inside the file.
    let mut twice = sound.to_vec();
    twice.push(("raw_data_retention", &[0], 5, 0));
    damaged(read_cdf(&cdf(0, &[100], &twice, &data[..]).0), "on top of each other");
    twice[2].0 = "somebody_elses";
    assert!(read_cdf(&cdf(0, &[100], &twice, &data).0).is_ok());
    // One that reaches past the end still tells that the file was cut.
    twice[2].3 = 300;
    damaged(read_cdf(&cdf(0, &[100], &twice, &data).0), "ends too early");
}

// Excel ------------------------------------------------------------------

/// A workbook of these sheets, given as XML of their rows. `parts` says which part each one names.
fn book(texts: &[&str], rows: &[String], parts: &[usize]) -> Vec<u8> {
    let each = |f: &dyn Fn(usize, usize) -> String| parts.iter().enumerate().map(|(i, p)| f(i, *p)).collect::<String>();
    let mut files = vec![
        ("xl/workbook.xml".to_string(), format!("<workbook><sheets>{}</sheets></workbook>", each(&|i, _| format!("<sheet name=\"S{i}\" r:id=\"r{i}\"/>")))),
        ("xl/_rels/workbook.xml.rels".into(), format!("<Relationships>{}</Relationships>", each(&|i, p| format!("<Relationship Id=\"r{i}\" Target=\"worksheets/sheet{p}.xml\"/>")))),
        ("xl/sharedStrings.xml".into(), format!("<sst>{}</sst>", texts.iter().map(|t| format!("<si><t>{t}</t></si>")).collect::<String>())),
    ];
    files.extend(rows.iter().enumerate().map(|(i, r)| (format!("xl/worksheets/sheet{i}.xml"), format!("<worksheet><sheetData>{r}</sheetData></worksheet>"))));
    pack(&files, true).unwrap()
}
fn known_sheet(column: &str) -> String {
    let head = format!("<row><c t=\"s\"><v>0</v></c><c r=\"{column}1\" t=\"s\"><v>1</v></c></row>");
    head + &bell(600).enumerate().map(|(i, y)| format!("<row><c><v>{}</v></c><c r=\"{column}{}\"><v>{y}</v></c></row>", i as f64 / 100.0, i + 2)).collect::<String>()
}
fn sheet(b: &[u8]) -> Result<isocratic_core::io::Read, ReadError> {
    let z = Zip::read(b)?;
    workbook::sheets(&z).and_then(|_| workbook::read(&z, 0, None))
}
fn too_large(b: &[u8], says: &str) {
    match soon("a workbook", || sheet(b)) {
        Err(e) => assert!(e.to_string().contains(says), "{e}"),
        Ok(_) => panic!("it was read"),
    }
}

#[test]
fn a_small_workbook_cannot_fill_the_memory() {
    let texts = ["Time (min)", "mAU"];
    for column in ["B", "CA"] {
        let r = sheet(&book(&texts, &[known_sheet(column)], &[0])).unwrap();
        assert_eq!((r.signals[0].values.len(), r.signals[0].units.as_str()), (600, "mAU"), "{column}");
    }
    // A hundred sheets of their own are fine.
    let many: Vec<String> = (0..100).map(|_| known_sheet("B")).collect();
    assert_eq!(workbook::sheets(&Zip::read(&book(&texts, &many, &(0..100).collect::<Vec<_>>())).unwrap()).unwrap().len(), 100);
    // One text of a million letters in 20,000 cells.
    let long = "x".repeat(1_000_000);
    let used: String = known_sheet("B") + &"<row><c t=\"s\"><v>2</v></c></row>".repeat(20_000);
    too_large(&book(&["Time (min)", "mAU", &long], &[used], &[0]), "far more cells and text");
    // The last column of Excel, in 100,000 rows.
    too_large(&book(&texts, &[known_sheet("B") + &"<row><c r=\"XFD1\"><v>1</v></c></row>".repeat(100_000)], &[0]), "far more cells and text");
    // Many sheets that are one, and more sheets than anybody makes.
    too_large(&book(&texts, &[known_sheet("B")], &[0; 300]), "one and the same");
    too_large(&book(&texts, &[known_sheet("B")], &[0; 2000]), "more than 1000 sheets");
    // A sheet that packs to a thousandth of its size.
    too_large(&book(&texts, &[" ".repeat(180_000_000)], &[0]), "larger than any trace");
}

// Agilent ----------------------------------------------------------------

/// A .ch file of one bell, `ms` between its points. `blocks` is what the header counts, if anything.
fn agilent(kind: u32, n: usize, ms: f64, blocks: Option<u32>) -> Vec<u8> {
    let (start, y) = (if kind < 100 { 1024 } else { 6144 }, bell(n).map(|v| (v * 10.0) as i32).collect::<Vec<_>>());
    let mut b = vec![0u8; start];
    let name = kind.to_string();
    b[0] = name.len() as u8;
    b[1..=name.len()].copy_from_slice(name.as_bytes());
    b[0x108..0x10C].copy_from_slice(&(start as u32 / 512 + 1).to_be_bytes());
    let end = ms * (n - 1) as f64;
    b[0x11E..0x122].copy_from_slice(&if [30, 130].contains(&kind) { (end as i32).to_be_bytes() } else { (end as f32).to_be_bytes() });
    let scale = if kind < 100 { 0x284 } else { 0x127C };
    b[scale..scale + 8].copy_from_slice(&1f64.to_be_bytes());
    match kind {
        179 => y.iter().for_each(|v| b.extend((*v as f64).to_le_bytes())),
        30 | 130 => {
            for (k, part) in y.chunks(4000).enumerate() {
                b.extend((0x1000 | part.len() as u16).to_be_bytes());
                part.iter().enumerate().for_each(|(i, v)| b.extend(((v - if k + i == 0 { 0 } else { y[k * 4000 + i - 1] }) as i16).to_be_bytes()));
            }
            b.extend([0, 0]);
        }
        _ => {
            let (mut level, mut slope) = (0, 0);
            for v in &y {
                b.extend(((v - level - slope) as i16).to_be_bytes());
                (slope, level) = (v - level, *v);
            }
        }
    }
    let blocks = blocks.unwrap_or(b.len().div_ceil(512) as u32);
    b[0x116..0x11A].copy_from_slice(&blocks.to_be_bytes());
    b
}

/// The run time comes from the header, so a file that lost its end would show every peak too late.
#[test]
fn an_agilent_trace_that_lost_its_end_is_refused() {
    for kind in [30, 81, 130, 179, 181] {
        // Speeds of GC, of a diode array and of a refractive index detector.
        for ms in [50.0, 200.0, 400.0, 432.0] {
            let whole = agilent(kind, 5000, ms, None);
            let s = read_ch(&whole).unwrap_or_else(|e| panic!("{kind} at {ms} ms: {e}")).signal;
            assert_eq!(s.values.len(), 5000);
            assert!((s.step_min * 60_000.0 - ms).abs() < 1e-3);
            let top = s.values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
            assert_eq!(top, 2500, "{kind}");
            // From a few points to half the file. Without the count of blocks too, as an old GC leaves
            // it. Then only the speed tells, and exactly half a file looks like one at half the speed.
            for blocks in [None, Some(0)].into_iter().take(if ms == 432.0 { 1 } else { 2 }) {
                for lost in [80, 400, 1000, 3000, 5000].into_iter().take(if blocks.is_some() { 4 } else { 5 }) {
                    let mut cut = agilent(kind, 5000, ms, blocks);
                    cut.truncate(cut.len() - lost);
                    if let Ok(r) = read_ch(&cut) {
                        panic!("{kind} at {ms} ms without {lost} bytes, blocks {blocks:?}: {} points", r.signal.values.len());
                    }
                }
            }
        }
    }
    // Zeros in place of the last thousand points, too few of them to be told from space after the end.
    let mut b = agilent(130, 5000, 50.0, Some(0));
    b.truncate(b.len() - 2 * 1000 - 4);
    b.extend([0; 400]);
    damaged(read_ch(&b), "seems to be missing");
    // MassHunter counts points there. When all are present, no speed is too odd.
    assert!(read_ch(&agilent(179, 5000, 333.3, Some(5000))).is_ok());
}

// Archives ---------------------------------------------------------------

#[test]
fn an_archive_of_too_many_runs_says_so() {
    let of = |n: usize, end: &str| pack(&(0..n).map(|i| (format!("r{i}{end}"), "x")).collect::<Vec<_>>(), false).unwrap();
    for end in [".D/DAD1A.ch", ".raw/_CHRO001.DAT", ".dx"] {
        assert!(Zip::read(&of(5000, end)).is_ok());
        match Zip::read(&of(5001, end)) {
            Err(e) => assert!(e.to_string().contains("5001 runs") && e.to_string().contains("open the folder"), "{e}"),
            Ok(_) => panic!("{end}"),
        }
    }
    // Many files in one run are one run.
    let one: Vec<(String, &str)> = (0..6000).map(|i| (format!("a.D/{i}.ch"), "x")).collect();
    assert!(Zip::read(&pack(&one, false).unwrap()).is_ok());
}
