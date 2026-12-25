# Architecture

`idh-smc` is organized in layers; each layer depends only on the layers above it in this table.

| Layer | Module | Status |
|---|---|---|
| Errors and shared types | `error`, `Point` | done |
| Finite-field arithmetic, scan orders, wavelet, color transform | `gf`, `scan`, `wavelet`, `color` | done |
| Lossless image codec | `image`, `arith` | done |
| Error correction | `rs`, `crc` | done |
| Matrix codec and rendering | `matrix`, `render` | done |
| Plane geometry | `geom` (with `vision` or `simulate`) | done |
| Photo decoding | `vision` (feature `vision`) | done |
| Distortion simulator | `simulate` (feature `simulate`) | done |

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
- `geom`: homographies — exact four-point solve, Hartley-normalized least-squares fit (h₃₃ = 1) and deterministic RANSAC; shared by the simulator and the decoder.
- `simulate` (public, feature `simulate`): `Distortion`, `SimPhoto`, `photograph` (the code on a cluttered background with perspective, lens distortion, flat occluders, blur, lighting gradient, noise, salt-and-pepper and JPEG-like quantization) and `trial` (photograph, decode, compare).
- `vision` (public `LumaView`, `rgb_to_luma`, `decode_photo`, `Detection`; feature `vision`, on by default):
  - `threshold`: tiled Otsu binarization with interpolated thresholds and a per-pixel reliability flag for low-contrast tiles;
  - `components` and `fiducials`: dark connected components with a quadrilateral fit (diagonal and axis extremes), marker reading through eight corner orderings, corner type, scale and module size;
  - `decode`: a 2×2 pyramid searched where the long side is 800–3200 px, full-resolution re-detection around each marker, a 3×3 majority pass when specks break markers, triple grouping by geometry, version estimate from marker spacing, RANSAC homography over the marker corners refined by a progressive alignment-mark search, per-cell homographies that also cover the outer edge, region binarization, a 3×3 vote per module, and erasures for weak, disputed or covered modules before Reed–Solomon, with a second try without erasures.

Robustness is enforced by `tests/vision_gating.rs` and reported by `tests/vision_report.rs` (see `BENCHMARKS.md`). `examples/real_photo_kit.rs` prints pages for checks against real phone photos.

## Browser demo (`idh-wasm`, not published)

A workspace member that runs the crate in a browser, with no server and no network:

- `idh-wasm/src/core.rs`: plain Rust, tested natively — `lab_run` (encode, simulate a photo, decode, compare SHA-256 hashes; every page value is range-checked so the simulator cannot panic or build a photo over 4000 px), `decode_gray`, `encode`, `sweep_cap`, `bench`.
- `idh-wasm/src/lib.rs`: `wasm_bindgen` wrappers that pass JSON strings and byte arrays.
- `idh-wasm/web/`: the page (Encode, Lab, Scan and Benchmark tabs), a module Web Worker that runs the WebAssembly, and `shared/lab.js` and `shared/scanner.js`, which talk to any backend with the JSON shapes in `shared/README.md`.
- `idh-wasm/examples/serve.rs`: a local file server on `127.0.0.1:8088` for development; `bench_native.rs` runs the browser benchmark natively.
