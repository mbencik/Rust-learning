use std::process::ExitCode;

fn fmt_xy(xy: &[(i32, i32)]) -> String {
    xy.iter()
        .map(|(x, y)| format!("{},{}", x, y))
        .collect::<Vec<_>>()
        .join(";")
}

fn norm_element(el: &gdsii::Element) -> String {
    use gdsii::Element::*;
    match el {
        Boundary(b) => format!("boundary layer={:?} datatype={:?} xy={}", b.layer, b.datatype, fmt_xy(&b.xy)),
        Path(p) => format!("path layer={:?} datatype={:?} width={:?} path_type={} xy={}", p.layer, p.datatype, p.width, p.path_type, fmt_xy(&p.xy)),
        SRef(r) => format!("sref sname={:?} xy={} strans={:#06x} mag={:?} angle={:?}", r.sname, fmt_xy(&r.xy), r.strans, r.mag, r.angle),
        ARef(r) => format!("aref sname={:?} colrow={:?} xy={} strans={:#06x} mag={:?} angle={:?}", r.sname, r.colrow, fmt_xy(&r.xy), r.strans, r.mag, r.angle),
        Text(t) => format!("text layer={:?} texttype={:?} presentation={:?} xy={} string={:?} strans={:#06x} mag={:?} angle={:?}", t.layer, t.texttype, t.presentation, fmt_xy(&t.xy), t.string, t.strans, t.mag, t.angle),
        Box(b) => format!("box layer={:?} boxtype={:?} xy={}", b.layer, b.boxtype, fmt_xy(&b.xy)),
        Node(n) => format!("node layer={:?} nodetype={:?} xy={}", n.layer, n.nodetype, fmt_xy(&n.xy)),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let mut dump = false;
    let mut norm = false;
    let mut raw = false;
    let mut file = None;
    for a in &args[1..] {
        if a == "--dump" {
            dump = true;
        } else if a == "--norm" {
            norm = true;
        } else if a == "--raw" {
            raw = true;
        } else if file.is_none() {
            file = Some(a.clone());
        } else {
            eprintln!("usage: gdsii <file.gds> [--dump]");
            return ExitCode::from(2);
        }
    }
    let Some(file) = file else {
        eprintln!("usage: gdsii <file.gds> [--dump]");
        return ExitCode::from(2);
    };

    match gdsii::read_file(&file) {
        Ok(lib) => {
            if raw {
                let mut f = std::fs::File::open(&file).unwrap();
                while let Some(r) = gdsii::records::read_record(&mut f).unwrap() {
                    let data = gdsii::records::decode_payload(r.dtype, &r.payload).unwrap();
                    println!("{} {} {:?}", r.rectype.name(), r.dtype, data);
                }
                return ExitCode::SUCCESS;
            }
            println!("library: {} (GDSII version {:?})", lib.name, lib.version);
            println!(
                "units: {} user units per db unit, {} meters per db unit",
                lib.user_unit_per_db_unit, lib.meters_per_db_unit
            );
            println!("structures: {}", lib.structures.len());
            if norm {
                println!("LIB {} version={:?}", lib.name, lib.version);
                println!("UNITS {} {}", lib.user_unit_per_db_unit, lib.meters_per_db_unit);
                for (name, s) in &lib.structures {
                    println!("CELL {}", name);
                    for el in &s.elements {
                        println!("  {}", norm_element(el));
                    }
                }
                return ExitCode::SUCCESS;
            }
            for (name, s) in &lib.structures {
                let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
                for el in &s.elements {
                    *counts.entry(el.kind()).or_default() += 1;
                }
                let summary = if counts.is_empty() {
                    "empty".to_string()
                } else {
                    counts
                        .iter()
                        .map(|(k, n)| format!("{} {}(s)", n, k))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                println!("  {}: {}", name, summary);
                if dump {
                    for el in &s.elements {
                        println!("    {:?}", el);
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}", e);
            ExitCode::FAILURE
        }
    }
}
