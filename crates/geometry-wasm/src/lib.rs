//! `crates/geometry` for the browser. Only translates types: the math, its docs and its
//! tests are there. World coordinates are in grid cells.

use leiqvtt_geometry::placement::{self, Corner, Snap};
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

/// `snap`: 0 free, 1 corners on grid junctions, 2 centered in whole cells.
fn snap_from(snap: u8) -> Snap {
    match snap {
        1 => Snap::Junctions,
        2 => Snap::Cells,
        _ => Snap::Free,
    }
}

fn edges(rect: Rect) -> Vec<f64> {
    vec![rect.min_x, rect.min_y, rect.max_x, rect.max_y]
}

/// Where a moved rectangle snaps to, as `[min_x, min_y, max_x, max_y]`.
#[wasm_bindgen(js_name = snapRect)]
pub fn snap_rect(min_x: f64, min_y: f64, max_x: f64, max_y: f64, snap: u8) -> Vec<f64> {
    let rect = Rect {
        min_x,
        min_y,
        max_x,
        max_y,
    };
    edges(placement::snapped(rect, snap_from(snap)))
}

/// A rectangle after dragging a corner (0 to 3, clockwise from the top left) to (`x`, `y`),
/// as `[min_x, min_y, max_x, max_y]`.
#[allow(clippy::too_many_arguments)] // plain numbers cross to JavaScript without glue objects
#[wasm_bindgen(js_name = resizeRect)]
pub fn resize_rect(
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    corner: u8,
    x: f64,
    y: f64,
    proportional: bool,
    snap: u8,
) -> Vec<f64> {
    let rect = Rect {
        min_x,
        min_y,
        max_x,
        max_y,
    };
    let corner = match corner {
        0 => Corner::TopLeft,
        1 => Corner::TopRight,
        2 => Corner::BottomRight,
        _ => Corner::BottomLeft,
    };
    edges(placement::resized(
        rect,
        corner,
        (x, y),
        proportional,
        snap_from(snap),
    ))
}
