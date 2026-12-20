# Architecture

`idh-smc` is organized in layers; each layer depends only on the layers above it in this table.

| Layer | Module | Status |
|---|---|---|
| Errors and shared types | `error`, `Point` | done |
| Finite-field arithmetic, scan orders, wavelet, color transform | `gf`, `scan`, `wavelet`, `color` | done |
| Lossless image codec | `image`, `arith` | done |
| Error correction | `rs`, `crc` | done |
| Matrix codec and rendering | `matrix`, `render` | done |
| Photo decoding | `vision` (feature `vision`) | planned |
| Distortion simulator | `simulate` (feature `simulate`) | planned |

## Data flow

```text
encode:  bytes or image → image codec → header + CRC-32 → Reed–Solomon → placement → mask → Matrix → render
decode:  photo → vision → Matrix → unmask → read placement → Reed–Solomon → header + CRC-32 check → bytes or image
```

## Current state

The crate skeleton (`Error`, `Point`) and the math core:

- `gf`: GF(2¹⁶) arithmetic through heap-allocated log/antilog tables (polynomial `0x1100B`).
- `scan` (public): Hilbert index/point functions; crate-internal raster, Morton and Hilbert scan orders over any grid size.
- `wavelet`: CDF 5/3 integer lifting in 1D and 2D for any size, exactly reversible.
- `color`: the reversible color transform.
- `arith`: the context-adaptive binary arithmetic coder (range coder, 12-bit adaptive probabilities).
- `crc`: CRC-32 (ISO-HDLC).
- `matrix` (public `Version`, `Matrix`, `EccLevel`, `Encoder`, `Decoded`, `PayloadKind`, `decode_matrix`): version layouts (scaled fiducials, timing, format areas, alignment marks, block-ordered data), BCH format word, the paper's eight masks with penalty selection, and the RS-protected, CRC-checked header (`FORMAT.md` §1–§8).
- `render` (public `RenderOptions`, `Matrix::render`).
- `rs`: systematic Reed–Solomon over GF(2¹⁶) with errors-and-erasures decoding (Berlekamp–Massey seeded with the erasure locator, log-domain syndromes and Chien search, Forney) and a final syndrome re-check; codewords up to 65,535 symbols.
- `image` (public): `compress` / `decompress` for 8-bit gray and RGB images, with `ImageView`, `OwnedImage` and `Channels`; header validation, coefficient contexts and a pixel CRC-32 check (format in `FORMAT.md` §9).
