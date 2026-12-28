//! Data model for the rectilinear partitioner.
//!
//! Coordinates are GDSII-native `i32` database units. All polygons are
//! rectilinear (axis-aligned edges).

/// Coordinate type (GDSII database unit).
pub type Coord = i32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Point {
    pub x: Coord,
    pub y: Coord,
}

/// Axis-aligned rectangle, half-open `[x0, x1) x [y0, y1)`.
///
/// Invariant: `x0 <= x1` and `y0 <= y1`; `is_empty()` marks the degenerate
/// case. `split_v`/`split_h` return `Some` only when the cut strictly divides
/// the rectangle into two non-empty halves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x0: Coord,
    pub y0: Coord,
    pub x1: Coord,
    pub y1: Coord,
}

impl Rect {
    pub fn new(x0: Coord, y0: Coord, x1: Coord, y1: Coord) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub fn area(self) -> i64 {
        if self.is_empty() {
            0
        } else {
            (self.x1 - self.x0) as i64 * (self.y1 - self.y0) as i64
        }
    }

    pub fn is_empty(self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    /// Shrink by `m` on every side (keep-out margin).
    pub fn inset(self, m: Coord) -> Rect {
        Rect::new(self.x0 + m, self.y0 + m, self.x1 - m, self.y1 - m)
    }

    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x0 && p.x < self.x1 && p.y >= self.y0 && p.y < self.y1
    }

    /// Split by a vertical line `x = cut`. Returns `None` if the cut does not
    /// divide the rectangle into two non-empty parts.
    pub fn split_v(self, cut: Coord) -> Option<(Rect, Rect)> {
        if cut > self.x0 && cut < self.x1 {
            Some((
                Rect::new(self.x0, self.y0, cut, self.y1),
                Rect::new(cut, self.y0, self.x1, self.y1),
            ))
        } else {
            None
        }
    }

    /// Split by a horizontal line `y = cut`. Returns `None` if the cut does not
    /// divide the rectangle into two non-empty parts.
    pub fn split_h(self, cut: Coord) -> Option<(Rect, Rect)> {
        if cut > self.y0 && cut < self.y1 {
            Some((
                Rect::new(self.x0, self.y0, self.x1, cut),
                Rect::new(self.x0, cut, self.x1, self.y1),
            ))
        } else {
            None
        }
    }
}

/// Rectilinear polygon (axis-aligned edges), CCW, last point != first point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Polygon {
    pub points: Vec<Point>,
}

impl Polygon {
    pub fn bounding_rect(&self) -> Rect {
        let mut it = self.points.iter();
        let first = it.next().expect("polygon must have at least one point");
        let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
        for p in it {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        Rect::new(x0, y0, x1, y1)
    }

    /// True if the polygon is a plain rectangle (4 corners).
    pub fn is_rectangular(&self) -> bool {
        self.points.len() == 4
    }
}

/// The whole chip geometry, shared and read-only after loading.
///
/// Requirements satisfied: `approx_bytes()` never exceeds
/// `MAX_IN_MEMORY` when the value is accepted by
/// [`crate::partition`]; `usable_rect()` is the boundary bounding box inset
/// by `margin` on every side.
#[derive(Debug, Clone)]
pub struct Geometry {
    /// Outer chip outline.
    pub boundary: Polygon,
    /// Obstacles inside the boundary.
    pub holes: Vec<Polygon>,
    /// Keep-out margin between the boundary and the usable area.
    pub margin: Coord,
}

impl Geometry {
    /// In-memory budget for the geometry model (10 MB).
    pub const MAX_IN_MEMORY: usize = 10 * 1024 * 1024;

    /// Usable area: bounding box of the boundary, inset by the margin.
    pub fn usable_rect(&self) -> Rect {
        self.boundary.bounding_rect().inset(self.margin)
    }

    /// Rough estimate of the in-memory footprint of this geometry.
    pub fn approx_bytes(&self) -> usize {
        let pts = self.boundary.points.len() + self.holes.iter().map(|h| h.points.len()).sum::<usize>();
        pts * std::mem::size_of::<Point>() + self.holes.len() * std::mem::size_of::<Polygon>()
    }
}
