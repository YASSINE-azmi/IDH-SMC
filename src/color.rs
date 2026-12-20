//! The reversible color transform (RCT) of JPEG 2000.
//!
//! It decorrelates red, green and blue into one luma and two chroma channels
//! using integers only, so it inverts exactly.
// Consumed by the image codec (G02).
#![cfg_attr(not(test), allow(dead_code))]

/// RGB → (Y, Cb, Cr): Y = ⌊(R + 2G + B) / 4⌋, Cb = B − G, Cr = R − G.
pub(crate) fn rct_forward(r: i32, g: i32, b: i32) -> (i32, i32, i32) {
    ((r + 2 * g + b) >> 2, b - g, r - g)
}

/// (Y, Cb, Cr) → RGB: G = Y − ⌊(Cb + Cr) / 4⌋, R = Cr + G, B = Cb + G.
pub(crate) fn rct_inverse(y: i32, cb: i32, cr: i32) -> (i32, i32, i32) {
    // Wrapping keeps corrupt input from panicking; callers range-check the result.
    let g = y.wrapping_sub(cb.wrapping_add(cr) >> 2);
    (cr.wrapping_add(g), g, cb.wrapping_add(g))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rct_round_trip() {
        let mut values: Vec<i32> = (0..=255).step_by(5).collect();
        values.extend([0, 1, 254, 255]);
        for &r in &values {
            for &g in &values {
                for &b in &values {
                    let (y, cb, cr) = rct_forward(r, g, b);
                    assert_eq!(rct_inverse(y, cb, cr), (r, g, b), "rgb ({r}, {g}, {b})");
                }
            }
        }
    }

    #[test]
    fn gray_has_zero_chroma() {
        assert_eq!(rct_forward(77, 77, 77), (77, 0, 0));
    }
}
