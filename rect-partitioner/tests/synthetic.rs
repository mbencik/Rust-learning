use rect_partitioner::{partition, Geometry, PartitionError, Partitioner, Point, Polygon, Rect};

fn rect_polygon(x0: i32, y0: i32, x1: i32, y1: i32) -> Polygon {
    Polygon {
        points: vec![
            Point { x: x0, y: y0 },
            Point { x: x1, y: y0 },
            Point { x: x1, y: y1 },
            Point { x: x0, y: y1 },
        ],
    }
}

fn geometry(margin: i32, holes: Vec<Polygon>) -> Geometry {
    Geometry {
        boundary: rect_polygon(0, 0, 100, 100),
        holes,
        margin,
    }
}

fn intersection(a: Rect, b: Rect) -> Rect {
    Rect::new(
        a.x0.max(b.x0),
        a.y0.max(b.y0),
        a.x1.min(b.x1),
        a.y1.min(b.y1),
    )
}

/// Invariants: result rectangles are non-empty, pairwise non-overlapping,
/// avoid all (clipped) holes, and together cover the whole usable area.
fn check_invariants(geo: &Geometry, result: &[Rect]) {
    let usable = geo.usable_rect();
    let mut holes: Vec<Rect> = geo
        .holes
        .iter()
        .map(|h| {
            let r = h.bounding_rect();
            Rect::new(
                r.x0.max(usable.x0),
                r.y0.max(usable.y0),
                r.x1.min(usable.x1),
                r.y1.min(usable.y1),
            )
        })
        .filter(|r| !r.is_empty())
        .collect();

    let hole_area: i64 = holes.iter().map(|h| h.area()).sum();
    let result_area: i64 = result.iter().map(|r| r.area()).sum();
    assert_eq!(
        result_area,
        usable.area() - hole_area,
        "coverage mismatch (usable minus holes)"
    );

    for (i, a) in result.iter().enumerate() {
        assert!(!a.is_empty(), "empty rectangle in result");
        for b in &result[i + 1..] {
            assert!(
                intersection(*a, *b).is_empty(),
                "overlapping rectangles {a:?} and {b:?}"
            );
        }
        for h in &holes {
            assert!(
                intersection(*a, *h).is_empty(),
                "rectangle {a:?} covers hole {h:?}"
            );
        }
    }
    holes.clear();
}

#[test]
fn no_holes_single_rectangle() {
    let geo = geometry(0, vec![]);
    let result = partition(&geo, &Partitioner::new(true)).unwrap();
    assert_eq!(result, vec![Rect::new(0, 0, 100, 100)]);
}

#[test]
fn one_centered_hole() {
    let geo = geometry(0, vec![rect_polygon(40, 40, 60, 60)]);
    let result = partition(&geo, &Partitioner::new(true)).unwrap();
    check_invariants(&geo, &result);
    assert!(result.len() >= 2, "hole must split the region: {result:?}");
}

#[test]
fn two_holes() {
    let geo = geometry(
        0,
        vec![rect_polygon(20, 20, 40, 40), rect_polygon(60, 60, 80, 80)],
    );
    let result = partition(&geo, &Partitioner::new(false)).unwrap();
    check_invariants(&geo, &result);
}

#[test]
fn margin_shrinks_usable_area() {
    let geo = geometry(10, vec![rect_polygon(40, 40, 60, 60)]);
    let result = partition(&geo, &Partitioner::default()).unwrap();
    check_invariants(&geo, &result);
    for r in &result {
        assert!(r.x0 >= 10 && r.y0 >= 10 && r.x1 <= 90 && r.y1 <= 90);
    }
}

#[test]
fn hole_touching_margin_edge() {
    let geo = geometry(10, vec![rect_polygon(0, 40, 30, 60)]);
    let result = partition(&geo, &Partitioner::new(true)).unwrap();
    check_invariants(&geo, &result);
}

#[test]
fn empty_usable_region_errors() {
    let geo = geometry(60, vec![]);
    let err = partition(&geo, &Partitioner::default()).unwrap_err();
    assert!(matches!(err, PartitionError::EmptyUsableRegion));
}

#[test]
fn non_rectangular_hole_errors() {
    let l_shape = Polygon {
        points: vec![
            Point { x: 10, y: 10 },
            Point { x: 30, y: 10 },
            Point { x: 30, y: 20 },
            Point { x: 20, y: 20 },
            Point { x: 20, y: 30 },
            Point { x: 10, y: 30 },
        ],
    };
    let geo = geometry(0, vec![l_shape]);
    let err = partition(&geo, &Partitioner::default()).unwrap_err();
    assert!(matches!(err, PartitionError::NonRectilinear(_)));
}

#[test]
fn memory_budget_enforced() {
    // ~1.4M points * 8 bytes > 10 MB budget.
    let big = Polygon {
        points: (0..1_400_000)
            .map(|i| Point {
                x: (i % 1000) as i32,
                y: (i / 1000) as i32,
            })
            .collect(),
    };
    let geo = Geometry {
        boundary: big,
        holes: vec![],
        margin: 0,
    };
    let err = partition(&geo, &Partitioner::default()).unwrap_err();
    assert!(matches!(err, PartitionError::ExceedsMemoryBudget { .. }));
}

#[test]
fn cut_line_with_hole_edge_on_it() {
    // Chip 0..32 x 0..100. One 5x6 hole whose bottom edge lies on the line
    // y=1: the line alternates free (0..20 and 25..32) and hole-edge (20..25)
    // sections, but it is still ONE cut line.
    let geo = Geometry {
        boundary: rect_polygon(0, 0, 32, 100),
        holes: vec![rect_polygon(20, 1, 25, 6)],
        margin: 0,
    };
    let result = partition(&geo, &Partitioner::new(true)).unwrap();
    check_invariants(&geo, &result);
    // The horizontal line y=1 (len 32) is shorter than any vertical line
    // (len 100), so it is cut first. The hole is edge-coincident (y0 == 1)
    // and rides on the top side unsplit; the bottom strip is one rectangle.
    assert!(
        result.contains(&Rect::new(0, 0, 32, 1)),
        "bottom strip should be a single rectangle, got {result:?}"
    );
}

#[test]
fn thirty_holes_on_one_line() {
    // Chip 0..500 x 0..1000. 30 holes of 5x5 with their bottom edge on y=1,
    // in 3 groups of 10: pitch 12 (5 wide + 7 gap) within a group, 10 gap
    // between groups. The line y=1 is one cut of length 500.
    let mut holes = Vec::new();
    let mut x = 5i32;
    for _ in 0..3 {
        for _ in 0..10 {
            holes.push(rect_polygon(x, 1, x + 5, 6));
            x += 12;
        }
        x += 3; // 10-wide gap between groups
    }
    assert_eq!(holes.len(), 30);
    let geo = Geometry {
        boundary: rect_polygon(0, 0, 500, 1000),
        holes,
        margin: 0,
    };
    let result = partition(&geo, &Partitioner::new(true)).unwrap();
    check_invariants(&geo, &result);
    // y=1 (len 500) beats every vertical line (len 1000): one cut peels the
    // whole bottom strip; all 30 holes move to the top side unsplit.
    assert!(
        result.contains(&Rect::new(0, 0, 500, 1)),
        "bottom strip should be a single 500x1 rectangle, got {} rects",
        result.len()
    );
}
