# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-25

### Added

- Crate skeleton: error type, `Point`, crate documentation, licenses and CI.
- Math core: GF(2¹⁶) arithmetic, Hilbert/Morton/raster scan orders (`scan::hilbert_index`, `scan::hilbert_point`), CDF 5/3 integer lifting wavelet, reversible color transform.
- Lossless image codec (`image::compress`, `image::decompress`) with a CRC-32-checked header, and a compression report over a licensed test corpus.
- Reed–Solomon error correction over GF(2¹⁶) with errors and erasures, and decode-latency benchmarks up to a version-80 codeword.
- Matrix codes: versions 1–80 with version-scaled fiducials, `Encoder` (bytes or images, automatic or fixed version), `decode_matrix`, `Matrix::render`, golden test vectors and a capacity table.
- Photo decoding (feature `vision`, on by default): `decode_photo` finds every code in a grayscale photo with multi-scale detection, perspective rectification with progressive alignment, adaptive binarization and erasure-aware error correction; `LumaView`, `rgb_to_luma`, `Detection`.
- Deterministic photo simulator (feature `simulate`): `Distortion`, `photograph`, `trial`, with robustness gates and a reporting suite.
- Regression tests on phone photos of printed codes; the decoder follows bent paper up to the edge of the code and retries without erasures when they exceed the parity.
- Examples: `encode_file`, `decode_photo`, `capacity_table`, `compression_report`, `real_photo_kit`.
- A browser demo (`idh-wasm`, not published) and wasm32 CI, including the golden vectors on `wasm32-wasip1`.
