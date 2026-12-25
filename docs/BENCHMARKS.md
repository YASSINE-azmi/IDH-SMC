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

Largest payload in bytes (after the 11-byte header) for every version and error-correction level, from `cargo run --example capacity_table`. These numbers follow from the format and are the same on every machine.

<details><summary>All 80 versions</summary>

| Version | Modules | Low | Medium | Quartile | High |
|---|---|---|---|---|---|
| 1 | 21×21 | 15 | 11 | 7 | 1 |
| 2 | 25×25 | 35 | 27 | 21 | 9 |
| 3 | 29×29 | 59 | 47 | 35 | 21 |
| 4 | 33×33 | 87 | 69 | 53 | 33 |
| 5 | 37×37 | 117 | 95 | 75 | 45 |
| 6 | 41×41 | 151 | 123 | 97 | 61 |
| 7 | 45×45 | 173 | 141 | 111 | 71 |
| 8 | 49×49 | 213 | 177 | 139 | 89 |
| 9 | 53×53 | 259 | 213 | 169 | 109 |
| 10 | 57×57 | 307 | 255 | 201 | 131 |
| 11 | 61×61 | 359 | 297 | 237 | 153 |
| 12 | 65×65 | 415 | 345 | 273 | 179 |
| 13 | 69×69 | 475 | 393 | 313 | 205 |
| 14 | 73×73 | 519 | 429 | 341 | 225 |
| 15 | 77×77 | 585 | 485 | 387 | 253 |
| 16 | 81×81 | 655 | 543 | 433 | 285 |
| 17 | 85×85 | 729 | 605 | 483 | 317 |
| 18 | 89×89 | 807 | 669 | 533 | 353 |
| 19 | 93×93 | 887 | 737 | 587 | 389 |
| 20 | 97×97 | 971 | 807 | 645 | 425 |
| 21 | 101×101 | 1035 | 861 | 687 | 453 |
| 22 | 105×105 | 1127 | 937 | 747 | 495 |
| 23 | 109×109 | 1221 | 1017 | 811 | 537 |
| 24 | 113×113 | 1321 | 1099 | 877 | 581 |
| 25 | 117×117 | 1423 | 1185 | 945 | 627 |
| 26 | 121×121 | 1529 | 1273 | 1017 | 673 |
| 27 | 125×125 | 1639 | 1365 | 1089 | 723 |
| 28 | 129×129 | 1723 | 1433 | 1145 | 759 |
| 29 | 133×133 | 1839 | 1531 | 1223 | 811 |
| 30 | 137×137 | 1959 | 1631 | 1303 | 865 |
| 31 | 141×141 | 2085 | 1735 | 1385 | 921 |
| 32 | 145×145 | 2211 | 1841 | 1471 | 977 |
| 33 | 149×149 | 2343 | 1951 | 1559 | 1035 |
| 34 | 153×153 | 2479 | 2063 | 1649 | 1095 |
| 35 | 157×157 | 2579 | 2147 | 1715 | 1141 |
| 36 | 161×161 | 2721 | 2265 | 1811 | 1203 |
| 37 | 165×165 | 2867 | 2387 | 1907 | 1269 |
| 38 | 169×169 | 3017 | 2511 | 2007 | 1335 |
| 39 | 173×173 | 3169 | 2639 | 2109 | 1403 |
| 40 | 177×177 | 3327 | 2769 | 2213 | 1473 |
| 41 | 181×181 | 3441 | 2865 | 2291 | 1523 |
| 42 | 185×185 | 3605 | 3003 | 2399 | 1597 |
| 43 | 189×189 | 3773 | 3141 | 2511 | 1671 |
| 44 | 193×193 | 3901 | 3249 | 2597 | 1727 |
| 45 | 197×197 | 4075 | 3393 | 2713 | 1805 |
| 46 | 201×201 | 4253 | 3543 | 2831 | 1885 |
| 47 | 205×205 | 4435 | 3693 | 2953 | 1965 |
| 48 | 209×209 | 4621 | 3849 | 3077 | 2047 |
| 49 | 213×213 | 4809 | 4005 | 3203 | 2131 |
| 50 | 217×217 | 5001 | 4167 | 3331 | 2217 |
| 51 | 221×221 | 5151 | 4291 | 3431 | 2283 |
| 52 | 225×225 | 5351 | 4457 | 3563 | 2373 |
| 53 | 229×229 | 5555 | 4627 | 3699 | 2463 |
| 54 | 233×233 | 5761 | 4799 | 3837 | 2555 |
| 55 | 237×237 | 5973 | 4975 | 3977 | 2649 |
| 56 | 241×241 | 6187 | 5153 | 4121 | 2743 |
| 57 | 245×245 | 6405 | 5335 | 4265 | 2841 |
| 58 | 249×249 | 6571 | 5475 | 4377 | 2915 |
| 59 | 253×253 | 6797 | 5661 | 4527 | 3015 |
| 60 | 257×257 | 7025 | 5853 | 4679 | 3117 |
| 61 | 261×261 | 7257 | 6045 | 4835 | 3219 |
| 62 | 265×265 | 7493 | 6243 | 4991 | 3325 |
| 63 | 269×269 | 7733 | 6441 | 5151 | 3431 |
| 64 | 273×273 | 7975 | 6645 | 5313 | 3539 |
| 65 | 277×277 | 8163 | 6801 | 5439 | 3621 |
| 66 | 281×281 | 8413 | 7009 | 5605 | 3733 |
| 67 | 285×285 | 8667 | 7221 | 5775 | 3845 |
| 68 | 289×289 | 8925 | 7435 | 5945 | 3961 |
| 69 | 293×293 | 9185 | 7653 | 6119 | 4077 |
| 70 | 297×297 | 9449 | 7873 | 6297 | 4193 |
| 71 | 301×301 | 9717 | 8097 | 6475 | 4313 |
| 72 | 305×305 | 9925 | 8269 | 6613 | 4405 |
| 73 | 309×309 | 10201 | 8499 | 6797 | 4527 |
| 74 | 313×313 | 10479 | 8731 | 6983 | 4651 |
| 75 | 317×317 | 10761 | 8967 | 7171 | 4777 |
| 76 | 321×321 | 11049 | 9205 | 7361 | 4905 |
| 77 | 325×325 | 11337 | 9447 | 7555 | 5033 |
| 78 | 329×329 | 11631 | 9691 | 7751 | 5163 |
| 79 | 333×333 | 11859 | 9879 | 7901 | 5265 |
| 80 | 337×337 | 12159 | 10131 | 8103 | 5397 |

</details>

Selected rows: version 50 holds 4,167 bytes at Medium; version 65, 6,801 bytes at Medium; version 80, 10,131 bytes at Medium and 8,103 bytes at Quartile.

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

The browser demo's Benchmark tab encodes a full code at ECC Medium and decodes its module grid (Reed–Solomon included, no photo), 5 runs each, median shown. "Damaged" flips modules to spend about 80 % of the error budget. Measured on the same laptop in Chromium 156 on Windows 11, next to the same benchmark run natively (`cargo run -p idh-wasm --release --example bench_native`):

| Version | Damage | wasm32 encode | wasm32 decode | Native encode | Native decode |
|---|---|---|---|---|---|
| 10 | clean | 5.7 ms | 0.9 ms | 2.4 ms | 0.6 ms |
| 10 | damaged | 1.5 ms | 0.5 ms | 2.5 ms | 0.6 ms |
| 40 | clean | 37.5 ms | 12.3 ms | 41.0 ms | 12.9 ms |
| 40 | damaged | 32.2 ms | 19.8 ms | 41.5 ms | 22.3 ms |
| 80 | clean | 228.0 ms | 81.8 ms | 246.3 ms | 97.9 ms |
| 80 | damaged | 221.2 ms | 158.5 ms | 220.1 ms | 154.2 ms |

WebAssembly runs this integer-only pipeline at about native speed. The first version-10 row includes start-up work, and the browser's timer resolution limits the smallest timings; differences under about 20 % are within run-to-run noise on this laptop.

## Photo decoding robustness

### Synthetic photos

Simulated photos from the `simulate` feature: the rendered code on a cluttered background, warped in perspective, then degraded. Each photo uses a different seed and in-plane rotation (37° steps). A version 10 code carries 120 bytes and a version 80 code 6,000 bytes. A trial succeeds when the exact payload is decoded; in every trial below, a photo that failed decoded nothing rather than wrong data.

**Gates** (`cargo test --all-features --test vision_gating`, 60 photos each; the build fails below 95 %):

| Condition | Code | Required |
|---|---|---|
| tilt 45° | V10 Medium | ≥ 95 % |
| tilt 30°, 6 px per module | V80 Medium | ≥ 95 % |
| blur σ = 1.5 px at 5 px per module | V10 Medium | ≥ 95 % |
| salt-and-pepper 10 % | V10 Medium | ≥ 95 % |
| illumination gradient 40 % | V10 Medium | ≥ 95 % |
| JPEG quality 70 | V10 Medium | ≥ 95 % |
| flat occlusion 5 % / 10 % / 20 % | V10 Medium / Quartile / High | ≥ 95 % |
| code spanning 25 % of a 24-megapixel frame | V80 Medium | ≥ 19 of 20 |

**Beyond the gates** (`cargo test --release --all-features --test vision_report -- --ignored --nocapture`, 40 photos each):

| Condition | Code | Decoded |
|---|---|---|
| tilt 60° | V10 Medium | 26/40 |
| tilt 75° | V10 Medium | 0/40 |
| tilt 45° | V80 Medium | 30/40 |
| flat occlusion 30 % | V10 High | 40/40 |
| flat occlusion 40 % | V10 High | 5/40 |
| tilt 25°, blur σ = 1, noise σ = 8, gradient 20 %, JPEG 80 | V10 Medium | 40/40 |

Decode time for a V80 code spanning 30 % of the photo's long side, median of 5, release build, same machine and toolchain as above:

| Photo | Median decode time |
|---|---|
| 12 MP (4000 × 3000) | 603 ms |
| 48 MP (8000 × 6000) | 893 ms |

Large photos are searched on halved copies (long side 800–3200 px) and revisited at full resolution only around each marker and inside each code.

### Real photos

The codes of `examples/real_photo_kit.rs` (0.55 mm per module), printed on office paper and photographed by hand in room light with a Samsung Galaxy A27 (12 megapixels). `cargo test --all-features --test real_photos` decodes each photo, scaled to 3000 pixels on the long side, and compares the payload's SHA-256. "Corrected" and "erased" count 16-bit symbols, as printed by `examples/decode_photo.rs`.

| Photo | Code | Corrected | Erased |
|---|---|---|---|
| from above | V63 Medium | 219 | 0 (second try, without erasures) |
| tilted | V63 Medium | 39 | 892 |
| a finger over one edge | V49 High | 69 | 443 |
| from above, code filling the picture | V80 Quartile | 20 | 175 |
| tilted | V80 Quartile | 34 | 981 |
| uneven light | V80 Quartile | 8 | 289 |

This is one print, one phone and six photos: evidence that the decoder works on paper, not a success rate. The finger covers only a small part of the code, so larger covered areas are tested on simulated photos only. Photos reduced to 1200 × 1600 pixels by a messaging app leave 2.3–3.2 pixels per module; of seven such photos (these six and a V65 card), six decoded, so original photos are the safer choice.
