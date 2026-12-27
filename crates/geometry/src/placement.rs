//! Where images go on a square grid (docs/TODO.md §3.1): their size when placed, and what
//! they snap to when moved and resized.

use crate::Rect;

/// How many pixels of an image cover a cell when it is placed.
pub const PIXELS_PER_CELL: f64 = 70.0;
/// Shortest and longest side of anything on a scene, in cells.
pub const SIDE_MIN: f64 = 0.1;
pub const SIDE_MAX: f64 = 1000.0;
/// Resizing stops here, so that snapping stays within [`SIDE_MAX`].
const RESIZE_MAX: f64 = SIDE_MAX - 1.0;
/// Rounding noise that doesn't count as reaching into another cell.
const NOISE: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Snap {
    Free,
    /// Corners go to grid junctions: map images.
    Junctions,
    /// Centered in the cells it takes: tokens.
    Cells,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl Rect {
    pub fn around(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            min_x: x - width / 2.0,
            min_y: y - height / 2.0,
            max_x: x + width / 2.0,
            max_y: y + height / 2.0,
        }
    }

    pub fn width(&self) -> f64 {
        self.max_x - self.min_x
    }

    pub fn height(&self) -> f64 {
        self.max_y - self.min_y
    }

    fn shifted(self, dx: f64, dy: f64) -> Self {
        Self {
            min_x: self.min_x + dx,
            min_y: self.min_y + dy,
            max_x: self.max_x + dx,
            max_y: self.max_y + dy,
        }
    }
}

/// A map image dropped with its center at (`x`, `y`): whole cells, by its size in pixels.
pub fn map_image(x: f64, y: f64, pixels: (u32, u32), snap: Snap) -> Rect {
    let cells = |pixels: u32| (f64::from(pixels) / PIXELS_PER_CELL).round().max(1.0);
    snapped(Rect::around(x, y, cells(pixels.0), cells(pixels.1)), snap)
}

/// A token dropped at (`x`, `y`): its longest side takes one cell.
pub fn token(x: f64, y: f64, pixels: (u32, u32), snap: Snap) -> Rect {
    let (width, height) = (f64::from(pixels.0.max(1)), f64::from(pixels.1.max(1)));
    let longest = width.max(height);
    let side = |pixels: f64| (pixels / longest).max(SIDE_MIN);
    snapped(Rect::around(x, y, side(width), side(height)), snap)
}

/// Moves `rect` to the closest place it snaps to, without resizing it.
pub fn snapped(rect: Rect, snap: Snap) -> Rect {
    let shift = |min: f64, max: f64| match snap {
        Snap::Free => 0.0,
        Snap::Junctions => {
            let (low, high) = (min.round() - min, max.round() - max);
            if high.abs() < low.abs() { high } else { low }
        }
        Snap::Cells => {
            let cells = (max - min - NOISE).ceil().max(1.0);
            let center = (min + max) / 2.0;
            (center - cells / 2.0).round() + cells / 2.0 - center
        }
    };
    rect.shifted(shift(rect.min_x, rect.max_x), shift(rect.min_y, rect.max_y))
}

/// Drags `corner` of `rect` to (`x`, `y`); the opposite corner stays. With `proportional`,
/// only one side can end on a grid line, so it takes the closest fit.
pub fn resized(
    rect: Rect,
    corner: Corner,
    (x, y): (f64, f64),
    proportional: bool,
    snap: Snap,
) -> Rect {
    let right = matches!(corner, Corner::TopRight | Corner::BottomRight);
    let down = matches!(corner, Corner::BottomLeft | Corner::BottomRight);
    let horizontal = Side::new(rect.min_x, rect.max_x, right);
    let vertical = Side::new(rect.min_y, rect.max_y, down);
    let ratio = rect.width() / rect.height();
    let mut width = horizontal.reach(x);
    let mut height = vertical.reach(y);
    // The smallest size that keeps both sides long enough.
    let (mut min_width, mut min_height) = (SIDE_MIN, SIDE_MIN);
    if proportional {
        min_width = SIDE_MIN * ratio.max(1.0);
        min_height = min_width / ratio;
        width = width
            .max(height * ratio)
            .min(RESIZE_MAX * ratio.min(1.0))
            .max(min_width);
        height = width / ratio;
    }
    width = width.clamp(min_width, RESIZE_MAX.max(min_width));
    height = height.clamp(min_height, RESIZE_MAX.max(min_height));
    match snap {
        Snap::Free => {}
        Snap::Junctions => {
            let by_width = horizontal.to_junction(width, min_width);
            let by_height = vertical.to_junction(height, min_height);
            (width, height) = if !proportional {
                (by_width, by_height)
            } else if (by_width - width).abs() <= (by_height * ratio - width).abs() {
                (by_width, by_width / ratio)
            } else {
                (by_height * ratio, by_height)
            };
        }
        Snap::Cells => {
            let whole = |side: f64| side.round().max(1.0);
            (width, height) = if proportional {
                let scale = whole(width.max(height)) / width.max(height);
                (width * scale, height * scale)
            } else {
                (whole(width), whole(height))
            };
        }
    }
    let (min_x, max_x) = horizontal.span(width);
    let (min_y, max_y) = vertical.span(height);
    let result = Rect {
        min_x,
        min_y,
        max_x,
        max_y,
    };
    if snap == Snap::Cells {
        snapped(result, snap)
    } else {
        result
    }
}

/// One direction of a resize: the end that stays, and which way the other one is.
struct Side {
    anchor: f64,
    sign: f64,
}

impl Side {
    fn new(min: f64, max: f64, grows: bool) -> Self {
        if grows {
            Self {
                anchor: min,
                sign: 1.0,
            }
        } else {
            Self {
                anchor: max,
                sign: -1.0,
            }
        }
    }

    /// The length that puts the free end at `to`; negative past the anchor.
    fn reach(&self, to: f64) -> f64 {
        (to - self.anchor) * self.sign
    }

    /// The length closest to `length` that ends on a grid line, and is at least `min`.
    fn to_junction(&self, length: f64, min: f64) -> f64 {
        let mut line = (self.anchor + self.sign * length).round();
        while self.reach(line) < min - NOISE {
            line += self.sign;
        }
        self.reach(line)
    }

    fn span(&self, length: f64) -> (f64, f64) {
        let end = self.anchor + self.sign * length;
        (self.anchor.min(end), self.anchor.max(end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Rect {
        Rect {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    fn close(a: Rect, b: Rect) {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(
            near(a.min_x, b.min_x)
                && near(a.min_y, b.min_y)
                && near(a.max_x, b.max_x)
                && near(a.max_y, b.max_y),
            "{a:?} isn't {b:?}"
        );
    }

    #[test]
    fn map_images_take_whole_cells_on_junctions() {
        let placed = map_image(0.3, 0.2, (1400, 2100), Snap::Junctions);
        close(placed, rect(-10.0, -15.0, 10.0, 15.0));
        assert_eq!(map_image(0.0, 0.0, (3, 5000), Snap::Free).width(), 1.0);
        assert_eq!(map_image(0.0, 0.0, (3, 5000), Snap::Free).height(), 71.0);
    }

    #[test]
    fn tokens_fit_in_the_cell_they_are_dropped_on() {
        close(
            token(3.9, -0.1, (500, 500), Snap::Cells),
            rect(3.0, -1.0, 4.0, 0.0),
        );
        // Twice as tall as wide: centered in the cell.
        close(
            token(3.9, 2.2, (400, 800), Snap::Cells),
            rect(3.25, 2.0, 3.75, 3.0),
        );
        close(
            token(3.9, 2.2, (400, 800), Snap::Free),
            rect(3.65, 1.7, 4.15, 2.7),
        );
    }

    #[test]
    fn moving_snaps_the_closest_corner() {
        close(
            snapped(rect(0.4, 0.0, 2.9, 2.0), Snap::Junctions),
            rect(0.5, 0.0, 3.0, 2.0),
        );
        let free = rect(0.4, 0.3, 2.9, 2.0);
        assert_eq!(snapped(free, Snap::Free), free);
    }

    #[test]
    fn a_corner_snaps_to_the_junction_closest_to_the_pointer() {
        let start = rect(0.0, 0.0, 4.0, 2.0);
        close(
            resized(
                start,
                Corner::BottomRight,
                (6.6, 5.2),
                false,
                Snap::Junctions,
            ),
            rect(0.0, 0.0, 7.0, 5.0),
        );
        close(
            resized(start, Corner::TopLeft, (-1.4, -0.6), false, Snap::Junctions),
            rect(-1.0, -1.0, 4.0, 2.0),
        );
        close(
            resized(start, Corner::TopRight, (5.3, -0.7), false, Snap::Free),
            rect(0.0, -0.7, 5.3, 2.0),
        );
    }

    #[test]
    fn proportional_resizing_takes_the_closest_fit() {
        let start = rect(0.0, 0.0, 3.0, 2.0);
        // 4.6 × 3.07: a height of 3 (4.5 wide) is closer than a width of 5.
        close(
            resized(
                start,
                Corner::BottomRight,
                (4.6, 1.0),
                true,
                Snap::Junctions,
            ),
            rect(0.0, 0.0, 4.5, 3.0),
        );
        for corner in [
            Corner::TopLeft,
            Corner::TopRight,
            Corner::BottomRight,
            Corner::BottomLeft,
        ] {
            for snap in [Snap::Free, Snap::Junctions, Snap::Cells] {
                let result = resized(start, corner, (7.7, -3.1), true, snap);
                let ratio = result.width() / result.height();
                assert!((ratio - 1.5).abs() < 1e-9, "{corner:?} {snap:?}: {ratio}");
            }
        }
    }

    #[test]
    fn dragging_past_the_other_corner_or_very_far_stays_valid() {
        let start = rect(0.5, 0.5, 20.5, 1.5);
        for proportional in [true, false] {
            for snap in [Snap::Free, Snap::Junctions, Snap::Cells] {
                for to in [(-50.0, -50.0), (0.5, 0.5), (1e7, 1e7)] {
                    let result = resized(start, Corner::BottomRight, to, proportional, snap);
                    for side in [result.width(), result.height()] {
                        assert!(
                            (SIDE_MIN - 1e-9..=SIDE_MAX).contains(&side),
                            "{proportional} {snap:?} {to:?}: {result:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn tokens_resize_by_whole_cells() {
        close(
            resized(
                rect(0.25, 0.0, 0.75, 1.0),
                Corner::BottomRight,
                (1.3, 2.1),
                true,
                Snap::Cells,
            ),
            rect(0.0, 0.0, 1.0, 2.0),
        );
    }
}
