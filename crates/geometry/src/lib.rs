//! Geometry for leiqvtt: grid math, placing and snapping images, and later visibility polygons, wall raycasting and fog
//! regions.
//!
//! Pure and WASM-compatible (AGENTS.md rules 6 and 7). **World coordinates are in grid
//! cells:** a square cell is 1 × 1, x grows to the right and y down. How many pixels a cell
//! takes is up to each client's zoom.

pub mod grid;
pub mod placement;

/// An axis-aligned rectangle in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}
