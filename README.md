# idh-smc

Deterministic high-density matrix codes for Rust: store bytes, or a small full-color image losslessly, in a printed code, and read it back from a camera photo, fully offline.

`idh-smc` implements the IDH-SMC architecture described by M. Idoufkir in *Deterministic High-Density Spatial Matrix Coding: A Paradigm Shift in Offline Visual Data Storage and Physical-to-Digital Asset Preservation* (2026): Hilbert-ordered integer CDF 5/3 wavelets, context-adaptive binary arithmetic coding, Reed–Solomon error correction over GF(2¹⁶), and perspective-robust photo decoding.

- **Verified round trips:** decoded payloads are checked by Reed–Solomon decoding and a CRC-32; a payload that can't be recovered and verified is an error, never wrong data.
- **Integer-only coding pipeline:** identical output on every platform, including `wasm32`.
- **Offline by design:** no network access, no external databases, no runtime dependencies.
- **Measured, reproducible numbers:** every figure below comes from this implementation; hardware and settings are in [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md).

## Install

```toml
[dependencies]
idh-smc = "0.1"
```

Features: `vision` (on by default) decodes photos; `simulate` adds the deterministic photo simulator used by the tests and the browser demo. The crate needs Rust 1.85 or newer and builds for `wasm32-unknown-unknown`.

## Quick start

Encode bytes, render the code, and read it back from the picture:

```rust
use idh_smc::{EccLevel, Encoder, LumaView, RenderOptions, decode_photo};

let code = Encoder::new().ecc(EccLevel::Quartile).encode_bytes(b"Water point B-12")?;
let picture = code.render(&RenderOptions::default());

let photo = LumaView::new(picture.width, picture.height, &picture.data)?;
let found = decode_photo(&photo)?;
assert_eq!(found[0].decoded.payload, b"Water point B-12");
# Ok::<(), idh_smc::Error>(())
```

Images go through `Encoder::encode_image` with an `image::ImageView`; a decoded image payload is restored with `image::decompress`. Two runnable examples cover whole files:

```sh
cargo run --example encode_file -- notes.txt code.png
cargo run --example decode_photo -- photo.jpg > notes.txt
```

## Capacity

Largest payload in bytes for a few versions; all 80 are in [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md#capacity). Error-correction levels spend 10, 25, 40 or 60 % of the code on parity.

| Version | Modules | Low | Medium | Quartile | High |
|---|---|---|---|---|---|
| 10 | 57×57 | 307 | 255 | 201 | 131 |
| 40 | 177×177 | 3,327 | 2,769 | 2,213 | 1,473 |
| 65 | 277×277 | 8,163 | 6,801 | 5,439 | 3,621 |
| 80 | 337×337 | 12,159 | 10,131 | 8,103 | 5,397 |

## Compression

The lossless image codec on a licensed test corpus, compressed bytes including the 17-byte header ([full table](docs/BENCHMARKS.md#compression)):

| Image | Size | Raw | Compressed |
|---|---|---|---|
| Portrait (Sally Ride) | 256×256 RGB | 196,608 | 77,741 (2.53:1) |
| Earth from Apollo 17 | 256×256 RGB | 196,608 | 86,874 (2.26:1) |
| Screenshot | 256×160 RGB | 122,880 | 15,482 (7.94:1) |
| Chest X-ray | 224×256 gray | 57,344 | 26,599 (2.16:1) |

Small images as they would be stored on a card ([full table](docs/BENCHMARKS.md#card-image-budgets)): a typical portrait needs about 5 KB at 48×48 and 8 KB at 64×64 pixels, and a grayscale medical image about 5 KB at 96×96.

## Robustness

Measured on simulated photos; each row decodes at least 95 % of photos and is enforced by the test suite ([details and more conditions](docs/BENCHMARKS.md#photo-decoding-robustness)):

| Condition | Code |
|---|---|
| tilt 45°, any rotation | V10 Medium |
| tilt 30° | V80 Medium |
| blur σ = 1.5 px at 5 px per module | V10 Medium |
| salt-and-pepper 10 % / JPEG quality 70 / 40 % lighting gradient (each alone) | V10 Medium |
| 5 % / 10 % / 20 % of the code covered | V10 Medium / Quartile / High |
| version 80 code in a 24-megapixel photo | V80 Medium |

Six [phone photos of printed codes](docs/BENCHMARKS.md#real-photos), up to version 80, are part of the test suite as well. A photo that can't be decoded yields no result, never wrong data. Decoding a version 80 code takes about 0.6 s in a 12-megapixel photo and 0.9 s in a 48-megapixel photo on a laptop.

## Speed

Reed–Solomon decoding of a full version 80 codeword, native, median of criterion samples ([all sizes](docs/BENCHMARKS.md#native)):

| Parity | Clean | Maximum correctable damage |
|---|---|---|
| 25 % | 50.8 ms | 209.7 ms |
| 60 % | 139.7 ms | 825.7 ms |

Encoding a full code and decoding its module grid at ECC Medium, in a browser (Chromium 156) and natively on the same laptop ([details](docs/BENCHMARKS.md#wasm32)):

| Version | wasm32 encode | wasm32 decode | Native encode | Native decode |
|---|---|---|---|---|
| 10 | 5.7 ms | 0.9 ms | 2.4 ms | 0.6 ms |
| 40 | 37.5 ms | 12.3 ms | 41.0 ms | 12.9 ms |
| 80 | 228.0 ms | 81.8 ms | 246.3 ms | 97.9 ms |

## Browser demo

`idh-wasm/` in this repository runs the crate in a browser: encode text or an image, photograph the code with simulated damage and check the decode bit for bit, sweep one kind of damage, scan photos, and time it all. Everything runs locally in WebAssembly; see [`CONTRIBUTING.md`](CONTRIBUTING.md#benchmarks-and-the-browser-demo) to build and serve it.

## Implementation notes

The paper sets out the architecture and its mathematical building blocks. Turning it into a reusable library called for some concrete choices the paper leaves open, and a few extensions for printing and camera use: version-scaled fiducials, interior alignment marks, multi-scale detection, erasure decoding, a CRC-32 payload check and golden test vectors. Each choice is recorded with its reasoning in [`docs/DECISIONS.md`](docs/DECISIONS.md), and the code format is specified in [`docs/FORMAT.md`](docs/FORMAT.md).

## Documentation

- [API documentation](https://docs.rs/idh-smc)
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — how the crate is organized
- [`docs/FORMAT.md`](docs/FORMAT.md) — the code format specification
- [`docs/DECISIONS.md`](docs/DECISIONS.md) — engineering and implementation decisions
- [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md) — every measured number
- [`CHANGELOG.md`](CHANGELOG.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md)

## Credits

- **Development:** [Yassine Azmi](https://github.com/YASSINE-azmi), developer of this crate
- **Research:** [Mouaad Idoufkir](https://www.linkedin.com/in/mouaad-z4/), author of the paper *Deterministic High-Density Spatial Matrix Coding: A Paradigm Shift in Offline Visual Data Storage and Physical-to-Digital Asset Preservation* ([research post on LinkedIn](https://lnkd.in/p/eUtDNQvK)), which this crate is based on

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
