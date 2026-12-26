//! Guillotine partitioning: vertical/horizontal cuts through hole vertices.
//!
//! Algorithm:
//! 1. Start from the usable rectangle (boundary bounding box inset by margin).
//! 2. For each region, seed candidate cut lines from its holes' vertices:
//!    a vertical (`x = v.x`) and a horizontal (`y = v.y`) line per vertex,
//!    spanning the whole region extent.
//! 3. Pick the shortest line (ties: preferred direction, then smallest coord).
//! 4. Apply the cut: split the region rectangle; holes crossed by the cut are
//!    split in two (their new corner vertices are implicitly covered, since
//!    every hole vertex is already a candidate). A side without holes is a
//!    closed rectangle and goes to the result.
//! 5. Optional merge pass: merge adjacent rectangles for maximality.

use crate::model::{Coord, Geometry, Polygon, Rect};
use crate::PartitionError;

/// Configuration for the partitioning algorithm.
#[derive(Debug, Clone, Copy)]
pub struct Partitioner {
    /// Direction tiebreak for equally short cut lines: `true` = vertical
    /// lines first, `false` = horizontal first.
    pub vertical_first: bool,
    /// Run the post-pass that merges adjacent rectangles into larger ones.
    pub merge_pass: bool,
}

impl Partitioner {
    /// Create a partitioner with the given direction preference and the
    /// merge pass enabled.
    pub fn new(vertical_first: bool) -> Self {
        Self {
            vertical_first,
            merge_pass: true,
        }
    }
}

impl Default for Partitioner {
    fn default() -> Self {
        Self::new(true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orient {
    V,
    H,
}

/// One candidate cut line, spanning the full extent of its region.
#[derive(Debug, Clone, Copy)]
struct Cut {
    orient: Orient,
    coord: Coord,
    span0: Coord,
    span1: Coord,
    rank: u8,
}

impl Cut {
    fn len(&self) -> Coord {
        self.span1 - self.span0
    }
}

/// A region being partitioned: a rectangle plus the (rectangular) holes in it.
/// Holes are shared by value only when split by a cut; otherwise referenced
/// by the region that owns them.
struct Region {
    rect: Rect,
    holes: Vec<Rect>,
}

/// Partition the usable region of `geo` into hole-free rectangles.
///
/// Returns an error if the geometry exceeds the in-memory budget
/// ([`Geometry::MAX_IN_MEMORY`]), is not rectilinear, or has an empty
/// usable region.
pub fn partition(geo: &Geometry, p: &Partitioner) -> Result<Vec<Rect>, PartitionError> {
    let size = geo.approx_bytes();
    if size > Geometry::MAX_IN_MEMORY {
        return Err(PartitionError::ExceedsMemoryBudget {
            size,
            max: Geometry::MAX_IN_MEMORY,
        });
    }
    check_rectilinear(&geo.boundary)?;
    for hole in &geo.holes {
        if !hole.is_rectangular() {
            return Err(PartitionError::NonRectilinear(format!(
                "hole with {} vertices (only rectangular holes supported)",
                hole.points.len()
            )));
        }
    }

    let usable = geo.usable_rect();
    if usable.is_empty() {
        return Err(PartitionError::EmptyUsableRegion);
    }

    // Clip holes to the usable area; holes fully outside are irrelevant.
    let mut holes = Vec::with_capacity(geo.holes.len());
    for h in &geo.holes {
        let r = h.bounding_rect();
        let clipped = Rect::new(
            r.x0.max(usable.x0),
            r.y0.max(usable.y0),
            r.x1.min(usable.x1),
            r.y1.min(usable.y1),
        );
        if !clipped.is_empty() {
            holes.push(clipped);
        }
    }

    let mut result: Vec<Rect> = Vec::new();
    let mut stack = vec![Region {
        rect: usable,
        holes,
    }];

    while let Some(region) = stack.pop() {
        if region.holes.is_empty() {
            if !region.rect.is_empty() {
                result.push(region.rect);
            }
            continue;
        }
        let Some(cut) = best_cut(&region, p) else {
            // No line strictly inside the region: every hole edge lies on the
            // region boundary. If the holes tile the region completely there is
            // nothing to emit; otherwise the layout is degenerate.
            let covered: i64 = region.holes.iter().map(|h| h.area()).sum();
            if covered >= region.rect.area() {
                continue;
            }
            return Err(PartitionError::NoValidCut(region.rect));
        };
        let (a, b) = match cut.orient {
            Orient::V => region.rect.split_v(cut.coord).unwrap(),
            Orient::H => region.rect.split_h(cut.coord).unwrap(),
        };
        let mut a_holes = Vec::new();
        let mut b_holes = Vec::new();
        for h in region.holes {
            match cut.orient {
                Orient::V => {
                    if h.x1 <= cut.coord {
                        a_holes.push(h);
                    } else if h.x0 >= cut.coord {
                        b_holes.push(h);
                    } else {
                        // Cut crosses the hole: split it, adding the new
                        // corner vertices' lines implicitly via the seed.
                        a_holes.push(Rect::new(h.x0, h.y0, cut.coord, h.y1));
                        b_holes.push(Rect::new(cut.coord, h.y0, h.x1, h.y1));
                    }
                }
                Orient::H => {
                    if h.y1 <= cut.coord {
                        a_holes.push(h);
                    } else if h.y0 >= cut.coord {
                        b_holes.push(h);
                    } else {
                        a_holes.push(Rect::new(h.x0, h.y0, h.x1, cut.coord));
                        b_holes.push(Rect::new(h.x0, cut.coord, h.x1, h.y1));
                    }
                }
            }
        }
        stack.push(Region {
            rect: a,
            holes: a_holes,
        });
        stack.push(Region {
            rect: b,
            holes: b_holes,
        });
    }

    if p.merge_pass {
        merge_pass(&mut result);
    }
    Ok(result)
}

/// Pick the shortest valid cut line for `region`: shortest span first, then
/// the preferred direction, then the smallest coordinate (deterministic).
fn best_cut(region: &Region, p: &Partitioner) -> Option<Cut> {
    let r = region.rect;
    let rank = |o: Orient| -> u8 {
        let preferred = matches!(o, Orient::V) == p.vertical_first;
        if preferred {
            0
        } else {
            1
        }
    };
    let mut best: Option<Cut> = None;
    let mut consider = |cut: Cut| {
        // Valid only if the line strictly divides the region.
        let divides = match cut.orient {
            Orient::V => r.x0 < cut.coord && cut.coord < r.x1,
            Orient::H => r.y0 < cut.coord && cut.coord < r.y1,
        };
        if !divides {
            return;
        }
        let better = match &best {
            None => true,
            Some(b) => {
                (cut.len(), cut.rank, cut.coord, cut.orient as u8)
                    < (b.len(), b.rank, b.coord, b.orient as u8)
            }
        };
        if better {
            best = Some(cut);
        }
    };
    for h in &region.holes {
        for x in [h.x0, h.x1] {
            consider(Cut {
                orient: Orient::V,
                coord: x,
                span0: r.y0,
                span1: r.y1,
                rank: rank(Orient::V),
            });
        }
        for y in [h.y0, h.y1] {
            consider(Cut {
                orient: Orient::H,
                coord: y,
                span0: r.x0,
                span1: r.x1,
                rank: rank(Orient::H),
            });
        }
    }
    best
}

/// Repeatedly merge two rectangles that share a full edge into one larger
/// rectangle, until no merge is possible.
fn merge_pass(rects: &mut Vec<Rect>) {
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                if let Some(m) = merge_pair(rects[i], rects[j]) {
                    rects[j] = m;
                    rects.remove(i);
                    merged = true;
                    break 'outer;
                }
            }
        }
    }
}

/// If `a` and `b` share a full edge, return their union rectangle.
fn merge_pair(a: Rect, b: Rect) -> Option<Rect> {
    let same_y = a.y0 == b.y0 && a.y1 == b.y1;
    let same_x = a.x0 == b.x0 && a.x1 == b.x1;
    if same_y && a.x1 == b.x0 {
        return Some(Rect::new(a.x0, a.y0, b.x1, a.y1));
    }
    if same_y && b.x1 == a.x0 {
        return Some(Rect::new(b.x0, a.y0, a.x1, a.y1));
    }
    if same_x && a.y1 == b.y0 {
        return Some(Rect::new(a.x0, a.y0, a.x1, b.y1));
    }
    if same_x && b.y1 == a.y0 {
        return Some(Rect::new(a.x0, b.y0, a.x1, a.y1));
    }
    None
}

/// Verify a polygon has only axis-aligned edges.
fn check_rectilinear(poly: &Polygon) -> Result<(), PartitionError> {
    let n = poly.points.len();
    if n < 3 {
        return Err(PartitionError::NonRectilinear(
            "boundary has fewer than 3 points".into(),
        ));
    }
    for i in 0..n {
        let a = poly.points[i];
        let b = poly.points[(i + 1) % n];
        if a.x != b.x && a.y != b.y {
            return Err(PartitionError::NonRectilinear(format!(
                "boundary edge {i} is diagonal"
            )));
        }
    }
    Ok(())
}
