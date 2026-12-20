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

Reed–Solomon decoding (syndromes, Berlekamp–Massey, Chien search, Forney, and the final syndrome re-check), measured with `cargo bench --bench rs` (criterion, 20 samples) on 11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz, rustc 1.100.1 (20ddd0171 2026-11-25). "Symbol errors" is 0 (clean codeword) or the maximum correctable count, parity / 2, at random positions.

| Codeword | Parity | Symbol errors | Median decode time |
|---|---|---|---|
| 512 symbols (1 KB) | 10 % | 0 | 115.14 µs |
| 512 symbols (1 KB) | 10 % | 25 | 305.25 µs |
| 512 symbols (1 KB) | 25 % | 0 | 175.42 µs |
| 512 symbols (1 KB) | 25 % | 64 | 899.91 µs |
| 512 symbols (1 KB) | 40 % | 0 | 293.19 µs |
| 512 symbols (1 KB) | 40 % | 102 | 1.6018 ms |
| 512 symbols (1 KB) | 60 % | 0 | 460.05 µs |
| 512 symbols (1 KB) | 60 % | 153 | 3.4084 ms |
| 2,048 symbols (4 KB) | 10 % | 0 | 1.3194 ms |
| 2,048 symbols (4 KB) | 10 % | 102 | 3.5007 ms |
| 2,048 symbols (4 KB) | 25 % | 0 | 2.6413 ms |
| 2,048 symbols (4 KB) | 25 % | 256 | 11.791 ms |
| 2,048 symbols (4 KB) | 40 % | 0 | 4.6234 ms |
| 2,048 symbols (4 KB) | 40 % | 409 | 22.562 ms |
| 2,048 symbols (4 KB) | 60 % | 0 | 10.269 ms |
| 2,048 symbols (4 KB) | 60 % | 614 | 56.837 ms |
| 7,000 symbols (version 80) | 10 % | 0 | 20.538 ms |
| 7,000 symbols (version 80) | 10 % | 350 | 57.349 ms |
| 7,000 symbols (version 80) | 25 % | 0 | 51.833 ms |
| 7,000 symbols (version 80) | 25 % | 875 | 206.48 ms |
| 7,000 symbols (version 80) | 40 % | 0 | 103.26 ms |
| 7,000 symbols (version 80) | 40 % | 1400 | 555.48 ms |
| 7,000 symbols (version 80) | 60 % | 0 | 270.17 ms |
| 7,000 symbols (version 80) | 60 % | 2100 | 836.27 ms |

Timings on this laptop vary by up to about 2× between runs (power management and background load); the table is a single full run, not the best one. A clean version-80 codeword at ECC Medium (25 % parity) decodes in tens of milliseconds; the worst case is maximum damage at 60 % parity. A faster syndrome and locator path (the additive FFT of Section 3.4) is planned for a later release.

### wasm32

## Photo decoding robustness

### Synthetic photos

### Real photos
