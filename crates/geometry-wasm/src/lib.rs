//! `crates/geometry` for the browser. Only translates types: the math, its docs and its
//! tests are there. World coordinates are in grid cells.

use leiqvtt_geometry::{Rect, grid};
use wasm_bindgen::prelude::wasm_bindgen;

/// Segments `[x1, y1, x2, y2, …]` of the square grid's lines that cross a view, one per
/// cell.
#[wasm_bindgen(js_name = squareGridLines)]
pub fn square_grid_lines(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Vec<f64> {
    let view = Rect {
        min_x,
        min_y,
        max_x,
        max_y,
    };
    grid::square_lines(view)
}
