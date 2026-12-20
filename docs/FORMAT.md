# IDH-SMC format specification

**Status:** draft. Sections are filled in as each part of the format is implemented. This document is normative: the encoder and decoder follow it exactly, and golden test vectors pin it.

## 1. Versions and size

## 2. Fiducials

## 3. Timing tracks

## 4. Alignment marks

## 5. Format information

## 6. Data placement

## 7. Masking

## 8. Header and payload

## 9. Image payload

An image payload is a 17-byte header followed by one arithmetic-coded stream (all integers little-endian).

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | magic `IDHI` |
| 4 | 1 | coder version, `1` |
| 5 | 2 | width in pixels, 1–4096 |
| 7 | 2 | height in pixels, 1–4096 |
| 9 | 1 | channels: `1` (gray) or `3` (RGB) |
| 10 | 1 | flags: bit 0 = reversible color transform (RGB only); other bits must be 0 |
| 11 | 1 | wavelet levels, ≤ the level rule below |
| 12 | 1 | scan order: `0` raster, `1` Morton, `2` Hilbert |
| 13 | 4 | CRC-32 (ISO-HDLC) of the original pixel bytes |

**Planes.** Gray images have one plane. RGB images have three: Y, Cb, Cr when the color transform is on (Y = ⌊(R + 2G + B) / 4⌋, Cb = B − G, Cr = R − G), otherwise R, G, B. Planes are coded one after another in the same stream, each with fresh contexts.

**Transform.** Each plane gets `levels` rounds of the CDF 5/3 integer lifting transform, rows then columns, on the shrinking low-low band (whole-sample symmetric extension; any length ≥ 1; low-pass coefficients first). The encoder uses the level rule: halve until both sides of the low-low band are at most 8, at most 6 times.

**Subbands** are coded coarsest first: the final low-low band, then for each level from coarsest to finest the HL (top-right), LH (bottom-left) and HH (bottom-right) bands. Inside a band, coefficients follow the header's scan order; Morton and Hilbert walk the enclosing power-of-two square and skip cells outside the band.

**Coefficients.** Low-low coefficients are coded as residuals against the floor mean of their already-coded 4-neighbors (0 if none). Each coded value is: a *zero* flag (adaptive context chosen by subband kind and by the sum of the magnitudes of the already-coded 8-neighbors: 0, 1–2, 3–8, 9+), then a sign bit (bypass), then the magnitude minus one in unary over 14 adaptive bins, then — if all 14 are ones — the remainder in Exp-Golomb order 0 with bypass bits (prefix at most 24).

**Arithmetic coder.** A binary range coder: 32-bit range, carry-propagating low, 12-bit probabilities adapting with shift 5, renormalizing below 2²⁴; the encoder flushes 5 bytes. Reading past the end of the stream yields zero bytes.

**Decoding** reconstructs the pixels and rejects the payload if any value falls outside 0–255 or the CRC-32 doesn't match.

## 10. Rendering
