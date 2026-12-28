//! Grids. Square only for now; hexes come later (docs/TODO.md §3.1).

use crate::Rect;

/// Most lines per direction. No screen shows this many: it only bounds a bad request.
const MAX_LINES: f64 = 4096.0;

/// The lines of a square grid that cross `view`, one per cell, as segments
/// `[x1, y1, x2, y2, …]` that end at its edges: first the vertical ones, then the
/// horizontal ones.
///
/// Empty if the view makes no sense (not finite, empty, or far too large).
pub fn square_lines(view: Rect) -> Vec<f64> {
    let (Some(xs), Some(ys)) = (
        whole_numbers(view.min_x, view.max_x),
        whole_numbers(view.min_y, view.max_y),
    ) else {
        return Vec::new();
    };
    let vertical = xs.flat_map(|x| [x, view.min_y, x, view.max_y]);
    let horizontal = ys.flat_map(|y| [view.min_x, y, view.max_x, y]);
    vertical.chain(horizontal).collect()
}

/// The whole numbers from `min` to `max`, both included.
fn whole_numbers(min: f64, max: f64) -> Option<impl Iterator<Item = f64>> {
    let first = min.ceil();
    let count = max.floor() - first + 1.0;
    // Written so that NaN fails too.
    let sensible = max > min && count <= MAX_LINES;
    sensible.then(|| (0..count.max(0.0) as u32).map(move |n| first + f64::from(n)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Rect {
        Rect {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    /// The x of the vertical lines and the y of the horizontal ones.
    fn positions(view: Rect) -> (Vec<f64>, Vec<f64>) {
        let segments = square_lines(view);
        let (mut xs, mut ys) = (vec![], vec![]);
        for segment in segments.chunks(4) {
            if segment[0] == segment[2] {
                assert_eq!((segment[1], segment[3]), (view.min_y, view.max_y));
                xs.push(segment[0]);
            } else {
                assert_eq!((segment[0], segment[2]), (view.min_x, view.max_x));
                assert_eq!(segment[1], segment[3]);
                ys.push(segment[1]);
            }
        }
        (xs, ys)
    }

    #[test]
    fn one_line_per_cell_across_the_view() {
        let (xs, ys) = positions(view(-1.5, 0.25, 2.0, 1.75));
        assert_eq!(xs, [-1.0, 0.0, 1.0, 2.0]);
        assert_eq!(ys, [1.0]);
    }

    #[test]
    fn a_view_inside_a_cell_has_no_lines() {
        assert_eq!(square_lines(view(0.2, 0.2, 0.8, 0.8)), []);
    }

    /// Skipping some made the squares seem to grow when zooming out.
    #[test]
    fn every_line_is_there_however_large_the_view() {
        let (xs, ys) = positions(view(-200.0, 0.5, 200.0, 250.5));
        assert_eq!((xs.len(), ys.len()), (401, 250));
        assert!(xs.windows(2).all(|pair| pair[1] - pair[0] == 1.0));
    }

    #[test]
    fn nonsense_gives_no_lines() {
        for bad in [
            view(f64::NAN, 0.0, 1.0, 1.0),
            view(0.0, 0.0, f64::INFINITY, 1.0),
            view(0.0, 0.0, 1e9, 1.0),
            view(2.0, 0.0, 1.0, 1.0),
        ] {
            assert_eq!(square_lines(bad), [], "{bad:?}");
        }
    }
}
