# Architecture

`idh-smc` is organized in layers; each layer depends only on the layers above it in this table.

| Layer | Module | Status |
|---|---|---|
| Errors and shared types | `error`, `Point` | done |
| Finite-field arithmetic, scan orders, wavelet, color transform | `gf`, `scan`, `wavelet`, `color` | planned |
| Lossless image codec | `image` | planned |
| Error correction | `rs`, `crc` | planned |
| Matrix codec and rendering | `matrix`, `render` | planned |
| Photo decoding | `vision` (feature `vision`) | planned |
| Distortion simulator | `simulate` (feature `simulate`) | planned |

## Data flow

```text
encode:  bytes or image → image codec → header + CRC-32 → Reed–Solomon → placement → mask → Matrix → render
decode:  photo → vision → Matrix → unmask → Reed–Solomon → header + CRC-32 check → bytes or image
```

## Current state

The crate skeleton: the `Error` type, the `Point` type and the crate documentation.
