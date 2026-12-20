# Benchmarks

All numbers here are measured on this implementation. Each table states the hardware, toolchain and settings used.

## Compression

Lossless compression of the test corpus (`tests/data/corpus/`, sources and licenses in `tests/data/corpus/LICENSES.md`), measured with `cargo run --release --example compression_report` on 11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz, rustc 1.100.1 (20ddd0171 2026-11-25). Cells are compressed bytes (including the 17-byte header) and the ratio of raw pixel bytes to compressed bytes.

| Image | Size | Raw | Raster | Morton | Hilbert | Hilbert, no RCT |
|---|---|---|---|---|---|---|
| photo-aldrin-apollo11 | 254×256 | 195072 | 59053 (3.30:1) | 58686 (3.32:1) | 58931 (3.31:1) | 146213 (1.33:1) |
| photo-earth-apollo17 | 256×256 | 196608 | 87846 (2.24:1) | 87024 (2.26:1) | 86874 (2.26:1) | 134065 (1.47:1) |
| pixelart | 64×64 | 12288 | 5867 (2.09:1) | 5899 (2.08:1) | 5949 (2.07:1) | 5275 (2.33:1) |
| portrait-guion-bluford | 256×256 | 196608 | 92937 (2.12:1) | 91380 (2.15:1) | 90942 (2.16:1) | 112077 (1.75:1) |
| portrait-katherine-johnson | 256×256 | 196608 | 34771 (5.65:1) | 33602 (5.85:1) | 33377 (5.89:1) | 99415 (1.98:1) |
| portrait-mae-jemison | 256×256 | 196608 | 87584 (2.24:1) | 85353 (2.30:1) | 85086 (2.31:1) | 101817 (1.93:1) |
| portrait-sally-ride | 256×256 | 196608 | 80043 (2.46:1) | 78207 (2.51:1) | 77741 (2.53:1) | 97648 (2.01:1) |
| screenshot | 256×160 | 122880 | 14746 (8.33:1) | 15195 (8.09:1) | 15482 (7.94:1) | 33842 (3.63:1) |
| xray-chest-pa | 224×256 gray | 57344 | 26950 (2.13:1) | 26685 (2.15:1) | 26599 (2.16:1) | — |
| xray-hand | 180×256 gray | 46080 | 19552 (2.36:1) | 19088 (2.41:1) | 19051 (2.42:1) | — |

On this corpus, Hilbert ordering is slightly better than raster on photographs and X-rays (about 1–4 %), and raster is slightly better on the synthetic screenshot and pixel art. The reversible color transform makes natural color images 1.2–2.9× smaller.

## Card image budgets

Compressed size of small images as stored on cards (center-cropped square, Lanczos resize, default settings), same machine and command:

| Image | Kind | Side | Raw | Compressed |
|---|---|---|---|---|
| portrait-guion-bluford | portrait RGB | 48 | 6912 | 5212 |
| portrait-guion-bluford | portrait RGB | 56 | 9408 | 6678 |
| portrait-guion-bluford | portrait RGB | 64 | 12288 | 8294 |
| portrait-katherine-johnson | portrait RGB | 48 | 6912 | 1836 |
| portrait-katherine-johnson | portrait RGB | 56 | 9408 | 2361 |
| portrait-katherine-johnson | portrait RGB | 64 | 12288 | 2943 |
| portrait-mae-jemison | portrait RGB | 48 | 6912 | 5059 |
| portrait-mae-jemison | portrait RGB | 56 | 9408 | 6534 |
| portrait-mae-jemison | portrait RGB | 64 | 12288 | 8072 |
| portrait-sally-ride | portrait RGB | 48 | 6912 | 5001 |
| portrait-sally-ride | portrait RGB | 56 | 9408 | 6355 |
| portrait-sally-ride | portrait RGB | 64 | 12288 | 7876 |
| xray-chest-pa | medical gray | 64 | 4096 | 2629 |
| xray-chest-pa | medical gray | 80 | 6400 | 3784 |
| xray-chest-pa | medical gray | 96 | 9216 | 5201 |
| xray-hand | medical gray | 64 | 4096 | 2521 |
| xray-hand | medical gray | 80 | 6400 | 3664 |
| xray-hand | medical gray | 96 | 9216 | 4977 |

Typical portraits need about 5 KB at 48×48 and 8 KB at 64×64; a portrait on a plain background needs about 3 KB at 64×64. Grayscale medical images need about 5 KB at 96×96.

## Capacity

## Error-correction latency

### Native

Reed–Solomon decoding (syndromes, Berlekamp–Massey, Chien search, Forney, and the final syndrome re-check), measured with `cargo bench --bench rs` (criterion, 20 samples; the median of each benchmark's samples) on 11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz, rustc 1.100.1 (20ddd0171 2026-11-25). "Symbol errors" is 0 (clean codeword) or the maximum correctable count, parity / 2, at random positions.

| Codeword | Parity | Symbol errors | Median decode time |
|---|---|---|---|
| 512 symbols (1 KB codeword) | 10 % | 0 | 105 µs |
| 512 symbols (1 KB codeword) | 10 % | 25 | 335 µs |
| 512 symbols (1 KB codeword) | 25 % | 0 | 215 µs |
| 512 symbols (1 KB codeword) | 25 % | 64 | 917 µs |
| 512 symbols (1 KB codeword) | 40 % | 0 | 304 µs |
| 512 symbols (1 KB codeword) | 40 % | 102 | 1.7 ms |
| 512 symbols (1 KB codeword) | 60 % | 0 | 506 µs |
| 512 symbols (1 KB codeword) | 60 % | 153 | 3.5 ms |
| 2,048 symbols (4 KB codeword) | 10 % | 0 | 1.2 ms |
| 2,048 symbols (4 KB codeword) | 10 % | 102 | 3.6 ms |
| 2,048 symbols (4 KB codeword) | 25 % | 0 | 2.5 ms |
| 2,048 symbols (4 KB codeword) | 25 % | 256 | 11.1 ms |
| 2,048 symbols (4 KB codeword) | 40 % | 0 | 4.0 ms |
| 2,048 symbols (4 KB codeword) | 40 % | 409 | 22.0 ms |
| 2,048 symbols (4 KB codeword) | 60 % | 0 | 10.6 ms |
| 2,048 symbols (4 KB codeword) | 60 % | 614 | 56.6 ms |
| 7,000 symbols (version 80) | 10 % | 0 | 21.8 ms |
| 7,000 symbols (version 80) | 10 % | 350 | 58.0 ms |
| 7,000 symbols (version 80) | 25 % | 0 | 50.8 ms |
| 7,000 symbols (version 80) | 25 % | 875 | 209.7 ms |
| 7,000 symbols (version 80) | 40 % | 0 | 93.2 ms |
| 7,000 symbols (version 80) | 40 % | 1400 | 472.9 ms |
| 7,000 symbols (version 80) | 60 % | 0 | 139.7 ms |
| 7,000 symbols (version 80) | 60 % | 2100 | 825.7 ms |

Timings on this laptop vary by up to about 2× between runs (power management and background load); the table is a single full run, not the best one. A clean version-80 codeword at ECC Medium (25 % parity) decodes in tens of milliseconds; the worst case is maximum damage at 60 % parity. A faster syndrome and locator path (the additive FFT of Section 3.4) is planned for a later release.

### wasm32

## Photo decoding robustness

### Synthetic photos

### Real photos
