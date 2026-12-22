use isocratic_core::{integrate, io, VERSION};
use std::{fs, path::Path, process::exit};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["compare", dir] => {
            if let Err(e) = compare(Path::new(dir)) {
                eprintln!("{dir}: {e}");
                exit(1)
            }
        }
        ["trace", file] => match fs::read(file).map_err(|e| e.to_string()).and_then(|b| io::chemstation::read_ch(&b).map_err(|e| e.to_string())) {
            Ok(run) => {
                println!("minutes,{}", run.signal.units);
                for (i, v) in run.signal.values.iter().enumerate() {
                    println!("{:.6},{v}", run.signal.time(i));
                }
            }
            Err(e) => {
                eprintln!("{file}: {e}");
                exit(1)
            }
        },
        ["peaks", file] => match fs::read(file).map_err(|e| e.to_string()).and_then(|b| io::chemstation::read_ch(&b).map_err(|e| e.to_string())) {
            Ok(run) => {
                let found = integrate::integrate(&run.signal, &integrate::Settings::default());
                println!("{}", serde_json::to_string_pretty(&found).expect("peaks are plain numbers"));
            }
            Err(e) => {
                eprintln!("{file}: {e}");
                exit(1)
            }
        },
        ["--version"] | [] => println!("isocratic {VERSION}"),
        _ => {
            eprintln!("usage: isocratic compare <run.D> | peaks <file.ch> | trace <file.ch>");
            exit(2)
        }
    }
}

/// Integrates the first trace of a run and lists it beside the instrument's own peak table.
fn compare(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let run = io::chemstation::read_ch(&fs::read(dir.join("dad1A.ch"))?)?;
    let report = io::chemstation_report::read_report(&fs::read(dir.join("Report.TXT"))?);
    let ours = integrate::integrate(&run.signal, &integrate::Settings::default());
    let vendor = report.first().ok_or("the report has no peak table")?;
    println!("{}  {} points  ours {}  vendor {}", run.sample, run.signal.values.len(), ours.len(), vendor.peaks.len());
    for v in &vendor.peaks {
        let near = ours.iter().min_by(|a, b| {
            (a.retention_min - v.retention_min).abs().total_cmp(&(b.retention_min - v.retention_min).abs())
        });
        match near.filter(|p| (p.retention_min - v.retention_min).abs() < 0.05) {
            Some(p) => println!(
                "{:8.3} {} {:10.2} {:8.2} | {:8.3} {} {:10.2} {:8.2} | area {:+6.1}% height {:+6.1}%",
                v.retention_min, v.kind, v.area, v.height, p.retention_min, p.kind, p.area, p.height,
                (p.area / v.area - 1.0) * 100.0, (p.height / v.height - 1.0) * 100.0
            ),
            None => println!("{:8.3} {} {:10.2} {:8.2} | not found", v.retention_min, v.kind, v.area, v.height),
        }
    }
    Ok(())
}
