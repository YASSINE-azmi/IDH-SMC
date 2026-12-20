//! Connected dark components and their quadrilateral outlines.

/// A 4-connected component of dark pixels.
#[derive(Debug, Clone)]
pub(crate) struct Component {
    /// Number of pixels.
    pub(crate) area: usize,
    /// Quad corners from extreme points, in image order: top-left (min x+y),
    /// top-right (max x−y), bottom-right (max x+y), bottom-left (min x−y).
    pub(crate) quad: [(f64, f64); 4],
}

/// Labels the dark components of a `w × h` bit image and returns those with
/// `min_area ≤ area ≤ max_area` that don't touch the image border.
pub(crate) fn components(
    bits: &[bool],
    w: usize,
    h: usize,
    min_area: usize,
    max_area: usize,
) -> Vec<Component> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !bits[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut area = 0usize;
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        // Extreme points for the quad fit: along the diagonals (corners of an
        // upright square) and along the axes (corners of one turned 45°).
        let mut axis = [(usize::MAX, 0usize), (0, 0), (0, 0), (usize::MAX, 0)];
        let mut ext = [
            (i64::MAX, 0usize),
            (i64::MIN, 0),
            (i64::MIN, 0),
            (i64::MAX, 0),
        ];
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            area += 1;
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            let (s, d) = (x as i64 + y as i64, x as i64 - y as i64);
            if s < ext[0].0 {
                ext[0] = (s, i);
            }
            if d > ext[1].0 {
                ext[1] = (d, i);
            }
            if s > ext[2].0 {
                ext[2] = (s, i);
            }
            if d < ext[3].0 {
                ext[3] = (d, i);
            }
            if y < axis[0].0 {
                axis[0] = (y, i);
            }
            if x >= axis[1].0 {
                axis[1] = (x, i);
            }
            if y >= axis[2].0 {
                axis[2] = (y, i);
            }
            if x < axis[3].0 {
                axis[3] = (x, i);
            }
            let mut visit = |j: usize| {
                if bits[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < w {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - w);
            }
            if y + 1 < h {
                visit(i + w);
            }
        }
        let touches_border = x0 == 0 || y0 == 0 || x1 + 1 == w || y1 + 1 == h;
        if touches_border || area < min_area || area > max_area {
            continue;
        }
        // Pixel corners: push each extreme outward to the pixel's outer corner.
        let corner = |i: usize, dx: f64, dy: f64| ((i % w) as f64 + dx, (i / w) as f64 + dy);
        let diagonal = [
            corner(ext[0].1, 0.0, 0.0),
            corner(ext[1].1, 1.0, 0.0),
            corner(ext[2].1, 1.0, 1.0),
            corner(ext[3].1, 0.0, 1.0),
        ];
        let turned = [
            corner(axis[0].1, 0.5, 0.0),
            corner(axis[1].1, 1.0, 0.5),
            corner(axis[2].1, 0.5, 1.0),
            corner(axis[3].1, 0.0, 0.5),
        ];
        // The true corners span the largest quadrilateral.
        let quad = if quad_area(&turned) > quad_area(&diagonal) {
            turned
        } else {
            diagonal
        };
        out.push(Component { area, quad });
    }
    out
}

/// Area of a quadrilateral (shoelace formula).
pub(crate) fn quad_area(q: &[(f64, f64); 4]) -> f64 {
    let mut s = 0.0;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        s += a.0 * b.1 - b.0 * a.1;
    }
    s.abs() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_square_and_its_corners() {
        let (w, h) = (20, 20);
        let mut bits = vec![false; w * h];
        for y in 5..15 {
            for x in 4..14 {
                bits[y * w + x] = true;
            }
        }
        let c = components(&bits, w, h, 10, 1000);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].area, 100);
        assert_eq!(
            c[0].quad,
            [(4.0, 5.0), (14.0, 5.0), (14.0, 15.0), (4.0, 15.0)]
        );
        assert!((quad_area(&c[0].quad) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn border_touching_and_tiny_components_are_skipped() {
        let (w, h) = (10, 10);
        let mut bits = vec![false; w * h];
        bits[0] = true; // touches the border
        bits[5 * w + 5] = true; // area 1
        assert!(components(&bits, w, h, 2, 100).is_empty());
    }
}
