//! Rectilinear partitioner: splits a chip region (outer boundary + holes,
//! minus a keep-out margin) into maximal hole-free rectangles using only
//! vertical and horizontal guillotine cuts.
//!
//! # Guarantees
//!
//! [`partition`] returns rectangles that are non-empty, lie inside the
//! usable area, are pairwise non-overlapping, avoid all holes, and together
//! cover the usable area minus the holes. The in-memory geometry model is
//! bounded by [`Geometry::MAX_IN_MEMORY`] (10 MB).

pub mod model;
pub mod partition;

pub use model::{Geometry, Point, Polygon, Rect};
pub use partition::{partition, Partitioner};

use std::fmt;

/// Errors produced while loading geometry or partitioning.
#[derive(Debug)]
pub enum PartitionError {
    /// The geometry model would exceed the in-memory budget.
    ExceedsMemoryBudget { size: usize, max: usize },
    /// A polygon has a non-axis-aligned edge.
    NonRectilinear(String),
    /// The margin leaves no usable area.
    EmptyUsableRegion,
    /// A region with holes had no valid cut line (degenerate layout).
    NoValidCut(Rect),
}

impl fmt::Display for PartitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PartitionError::ExceedsMemoryBudget { size, max } => {
                write!(f, "geometry needs ~{size} bytes, budget is {max} bytes")
            }
            PartitionError::NonRectilinear(what) => {
                write!(f, "non-rectilinear geometry: {what}")
            }
            PartitionError::EmptyUsableRegion => {
                write!(f, "margin leaves no usable region")
            }
            PartitionError::NoValidCut(r) => {
                write!(f, "no valid cut line for region {r:?}")
            }
        }
    }
}

impl std::error::Error for PartitionError {}
