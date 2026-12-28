//! Experiment harness for the partitioner.
//!
//! Usage:
//!   cargo run --example experiment -- demo
//!       Run the built-in scenarios (each with vertical-first and
//!       horizontal-first tie-breaking) and print the resulting rectangles.
//!
//!   cargo run --example experiment -- <W> <H> <margin> [x0,y0,x1,y1 ...]
//!       Partition a custom W x H chip with the given holes, e.g.:
//!       cargo run --example experiment -- 100 100 10 40,40,60,60

use rect_partitioner::{partition, Geometry, Partitioner, Point, Polygon, Rect};

fn rect_poly(x0: i32, y0: i32, x1: i32, y1: i32) -> Polygon {
    Polygon {
        points: vec![
            Point { x: x0, y: y0 },
            Point { x: x1, y: y0 },
            Point { x: x1, y: y1 },
            Point { x: x0, y: y1 },
        ],
    }
}

fn run(name: &str, geo: &Geometry, vertical_first: bool) {
    let p = Partitioner::new(vertical_first);
    println!("== {name} (vertical_first={vertical_first}) ==");
    match partition(geo, &p) {
        Ok(rects) => {
            let mut sorted = rects.clone();
            sorted.sort_by_key(|r| (r.y0, r.x0, r.y1, r.x1));
            let area: i64 = rects.iter().map(|r| r.area()).sum();
            println!("usable: {:?}, holes: {}", geo.usable_rect(), geo.holes.len());
            for r in &sorted {
                println!("  rect ({},{})..({},{})  area {}", r.x0, r.y0, r.x1, r.y1, r.area());
            }
            println!("--> {} rectangles, total area {area}", rects.len());
        }
        Err(e) => println!("--> ERROR: {e}"),
    }
    println!();
}

fn demo() {
    let chip = |holes: Vec<Polygon>, margin: i32| Geometry {
        boundary: rect_poly(0, 0, 100, 100),
        holes,
        margin,
    };

    let scenarios: Vec<(&str, Geometry)> = vec![
        ("empty chip", chip(vec![], 0)),
        ("one centered hole", chip(vec![rect_poly(40, 40, 60, 60)], 0)),
        (
            "two holes",
            chip(vec![rect_poly(20, 20, 40, 40), rect_poly(60, 60, 80, 80)], 0),
        ),
        (
            "hole on a cut line (0..32 x 0..100)",
            Geometry {
                boundary: rect_poly(0, 0, 32, 100),
                holes: vec![rect_poly(20, 1, 25, 6)],
                margin: 0,
            },
        ),
        ("margin 10 + hole", chip(vec![rect_poly(40, 40, 60, 60)], 10)),
    ];

    // The 500-long line with 30 holes (3 groups of 10, pitch 12, group gap 10).
    let mut holes = Vec::new();
    let mut x = 5i32;
    for _ in 0..3 {
        for _ in 0..10 {
            holes.push(rect_poly(x, 1, x + 5, 6));
            x += 12;
        }
        x += 3;
    }
    let big = Geometry {
        boundary: rect_poly(0, 0, 500, 1000),
        holes,
        margin: 0,
    };

    for (name, geo) in &scenarios {
        run(name, geo, true);
        run(name, geo, false);
    }
    run("30 holes on one 500-long line", &big, true);
    run("30 holes on one 500-long line", &big, false);
}

fn parse_hole(s: &str) -> Option<Rect> {
    let v: Vec<i32> = s.split(',').filter_map(|t| t.trim().parse().ok()).collect();
    if v.len() == 4 {
        Some(Rect::new(v[0], v[1], v[2], v[3]))
    } else {
        None
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("demo") || args.is_empty() {
        demo();
        return;
    }
    let parse = |s: &str| s.trim().parse::<i32>();
    let (Ok(w), Ok(h), Ok(m)) = (parse(&args[0]), parse(&args[1]), parse(&args[2])) else {
        eprintln!("usage: experiment demo | <W> <H> <margin> [x0,y0,x1,y1 ...]");
        std::process::exit(2);
    };
    let mut holes = Vec::new();
    for a in &args[3..] {
        match parse_hole(a) {
            Some(r) => holes.push(rect_poly(r.x0, r.y0, r.x1, r.y1)),
            None => {
                eprintln!("bad hole spec '{a}', expected x0,y0,x1,y1");
                std::process::exit(2);
            }
        }
    }
    let geo = Geometry {
        boundary: rect_poly(0, 0, w, h),
        holes,
        margin: m,
    };
    let name = format!("custom {w}x{h} margin {m}");
    run(&name, &geo, true);
    run(&name, &geo, false);
}
