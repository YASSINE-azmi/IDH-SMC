# idh-smc

Deterministic high-density matrix codes for Rust: store bytes, or a small full-color image losslessly, in a printed code, and read it back from a camera photo, fully offline.

`idh-smc` implements the IDH-SMC architecture described by M. Idoufkir in *Deterministic High-Density Spatial Matrix Coding: A Paradigm Shift in Offline Visual Data Storage and Physical-to-Digital Asset Preservation* (2026): Hilbert-ordered integer CDF 5/3 wavelets, context-adaptive binary arithmetic coding, Reed–Solomon error correction over GF(2¹⁶), and perspective-robust photo decoding.

> **Status:** under active development; not yet published on crates.io.

## Goals

- **Verified round trips:** decoded payloads are checked by Reed–Solomon decoding and a CRC-32; a payload that can't be recovered and verified is an error.
- **Integer-only coding pipeline:** identical output on every platform, including `wasm32`.
- **Offline by design:** no network access and no external databases.
- **Measured, reproducible numbers:** every published figure comes from this implementation (see [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md)).

## Robustness

Measured on simulated photos (details and more conditions in [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md#photo-decoding-robustness)); each row decodes at least 95 % of photos and is enforced by the test suite:

| Condition | Code |
|---|---|
| tilt 45°, any rotation | V10 Medium |
| blur σ = 1.5 px at 5 px per module | V10 Medium |
| salt-and-pepper 10 %, JPEG quality 70, 40 % lighting gradient | V10 Medium |
| 20 % of the code covered | V10 High |
| version 80 code in a 24-megapixel photo | V80 Medium |

A photo that can't be decoded yields no result, never wrong data.

## Documentation

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — how the crate is organized
- [`docs/FORMAT.md`](docs/FORMAT.md) — the code format specification
- [`docs/DECISIONS.md`](docs/DECISIONS.md) — engineering and implementation decisions
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — how to build, test and contribute

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
