# Engineering and implementation decisions

This log records the concrete choices made while implementing the IDH-SMC architecture described in M. Idoufkir, *Deterministic High-Density Spatial Matrix Coding* (2026). The paper sets out the architecture and its mathematical building blocks; turning it into a reusable library calls for some choices the paper leaves open, plus a few extensions for printing and camera use. Each entry gives the decision and its rationale.

## D1 — Field polynomial (2026-12-20)

**Decision:** GF(2¹⁶) arithmetic uses the primitive polynomial of equation (16), x¹⁶ + x¹² + x³ + x + 1 (reduction constant `0x100B`).

**Rationale:** a single, documented field definition keeps encoders and decoders interoperable. A unit test confirms that α = 2 generates all 65,535 non-zero elements. The sample code in Listing 1 uses the constant `0x102B`; the implementation follows the equation.

## D2 — Transform and scan order (2026-12-20)

**Decision:** the two-dimensional CDF 5/3 lifting transform of Algorithm 2, with the Hilbert curve of Section 3.1 ordering the coefficients inside each subband.

**Rationale:** the locality benefit targeted by contribution C1 then applies exactly where the entropy coder uses it. A benchmark comparing Hilbert, raster and Morton orders will be recorded in [`BENCHMARKS.md`](BENCHMARKS.md).

## D3 — Encryption layering (2026-12-20)

**Decision:** the crate is encryption-agnostic. Applications that encrypt payloads, as Section 7 suggests, compress first, then encrypt with an authenticated scheme, then encode.

**Rationale:** compression can then use the image's structure, and authenticated encryption detects tampering.

## D4 — Entropy coder (2026-12-20)

**Decision:** a binary context-adaptive arithmetic coder (CABAC-style) using integer arithmetic only.

**Rationale:** a concrete, deterministic realization of Section 3.3 that produces identical output on every platform.

## D5 — Error-correction performance path (2026-12-20)

**Decision:** version 0.1 ships the classic syndrome, Berlekamp–Massey, Chien search and Forney decoder, benchmarked up to version 80 on native and `wasm32` targets. Integrating the Cantor-basis additive FFT of Section 3.4 is planned for a later release.

**Rationale:** a well-understood decoder first, with measured performance; the FFT path then becomes a focused optimization.

## D6 — Benchmarks (2026-12-20)

**Decision:** all published figures are measured on this implementation, with hardware and settings stated.

**Rationale:** anyone can reproduce them.

## D7 — Extensions for printing and cameras (2026-12-20)

**Decision:** version-scaled fiducials, interior alignment marks, multi-scale detection, a minimum-contrast erasure guard, erasure decoding, a CRC-32 payload check, odd image sizes in the wavelet, an optional reversible color transform, golden test vectors and a reserved header flags byte.

**Rationale:** these make printed codes robust to real cameras, lens distortion and partial occlusion, and keep the format stable over time. Each is specified in [`FORMAT.md`](FORMAT.md) as it lands.

## D8 — ARM CI job while the repository is private (2026-12-20)

**Decision:** the `ubuntu-24.04-arm` CI job runs only when the repository is public.

**Rationale:** free hosted ARM runners are available only to public repositories. Until then, the `macos-latest` job (Apple Silicon) already runs the full test suite on aarch64, so ARM coverage continues.

## D9 — Color transform on by default (2026-12-20)

**Decision:** RGB images use the reversible color transform unless a caller turns it off.

**Rationale:** on the test corpus it makes natural color images 1.2–2.9× smaller (see [`BENCHMARKS.md`](BENCHMARKS.md)); only the synthetic pixel art compresses better without it.

## D10 — Hilbert as the default coefficient scan order (2026-12-20)

**Decision:** coefficients are scanned in Hilbert order by default; raster and Morton remain available to the format.

**Rationale:** measured on the test corpus, the Hilbert order of Section 3.1 gives a small, consistent gain on photographs and X-rays (about 1–4 % over raster), the content cards carry. Synthetic images compress slightly better in raster order, so the scan order stays a header field.

## D11 — Coefficient model and image header (2026-12-20)

**Decision:** the zero flag's context uses the summed magnitudes of the already-coded 8-neighbors (four buckets) per subband kind; the low-low band is coded as residuals against the mean of its coded neighbors; the image header carries a CRC-32 of the pixels; a payload claiming more than 1024 samples per stream byte is rejected.

**Rationale:** neighbor magnitudes predict significance better than a plain non-zero count, and work with any scan order because only already-coded neighbors count. Predicting the low-low band removes most of its cost on small card images. The pixel CRC lets the image codec verify its own output, and the size check stops a few header bytes from forcing a large decode. All of it is specified in [`FORMAT.md`](FORMAT.md) §9.

## D12 — Format word and mask penalty (2026-12-20)

**Decision:** the format word carries the mask and error-correction level (5 bits) in a BCH(15,5) code, stored twice; the payload kind and format version live in the Reed–Solomon-protected header. The mask penalty keeps the paper's N1, N2 and N4, and its N3 term counts square windows with an entirely dark border — the shape of this format's fiducials — rather than QR-style 1:1:3:1:1 finder patterns.

**Rationale:** only the mask and level are needed before error correction, so a compact, well-studied 15-bit code suffices and leaves more room for data. The adapted N3 follows the intent of the paper's penalty — avoiding data that looks like a locator pattern — for the markers this format actually uses, and is cheap to evaluate on large versions.

## D13 — Marker candidates and homography fitting without extra dependencies (2026-12-20)

**Decision:** fiducial candidates are 4-connected dark components with a quadrilateral fitted from extreme points (instead of tracing contours with the Suzuki–Abe algorithm named in Section 5.1), and homographies are fitted by normalized least squares with h₃₃ = 1 inside RANSAC (equation 41) instead of an SVD from a linear-algebra library.

**Rationale:** a marker's border and dark inner cells form one component whose outline is the quadrilateral the decoder needs, so components give the same candidates with much less code. The normalized least-squares solve is numerically sound for the well-conditioned point sets this decoder sees. Together they keep the crate free of runtime dependencies, which keeps it small and easy to build for WebAssembly.

## D14 — Leftover modules in Hilbert order (2026-12-20)

**Decision:** data modules outside complete 4×4 blocks are placed along a Hilbert walk of the module grid, not row by row.

**Rationale:** a 16-bit symbol placed row by row across leftovers can stretch over many modules of one row, so a single occluder or smudge damages more symbols than it needs to. Along a Hilbert walk each leftover symbol stays compact. In simulated trials with flat occluders on a version 20 code at the Medium level, the share of photos decoded rose from 22 to 29 of 30 at 5 % occlusion and from 4 to 12 of 30 at 8 %; the stronger levels were unchanged.

## D15 — Occlusion tests sized to the error-correction budget (2026-12-20)

**Decision:** the occlusion test for a version 20 code runs at the Quartile level with 10 % of the code covered, instead of the Medium level with 15 % covered.

**Rationale:** a flat occluder erases every 16-bit symbol it touches, and symbols at its edge are only partly covered, so 15 % of the area erases well over 25 % of the symbols, which is more than the Medium level's parity can restore even when every covered module is correctly reported as an erasure. Measured over 30 simulated photos each after the covered-module detection was tuned: Medium decodes 29 at 5 % and 4 at 10 %; Quartile decodes 30 at 10 % and 25 at 15 %; High decodes 30 at 20 % and 29 at 25 %. Field cards that may be partly covered should use Quartile or High. The robustness gates follow the same budget: Medium at 5 %, Quartile at 10 % and High at 20 % coverage, each decoding at least 95 % of simulated photos.

## D16 — Slow reporting suite runs on demand (2026-12-20)

**Decision:** `tests/vision_report.rs` is marked `#[ignore]` and run with `--ignored` in release mode before releases and when robustness changes; the gating suite (`tests/vision_gating.rs`) always runs.

**Rationale:** the reporting suite simulates hundreds of photos, including 12- and 48-megapixel frames, and only prints rates and timings for [`BENCHMARKS.md`](BENCHMARKS.md). It asserts nothing a regular test run needs, and it would slow every run by minutes.

## D17 — Progressive alignment and corner-candidate quads (2026-12-20)

**Decision:** alignment marks are searched in order of distance from the corner markers, the homography is refit after each mark found, and each prediction is shifted by the nearest found mark's residual. Marker outlines are fitted from both diagonal and axis extreme points, keeping the larger quadrilateral.

**Rationale:** the twelve marker corners sit in three corners of the code, so small corner errors swing the fourth corner by several modules; measured on blurred photos, that alone made most failures, and with the true geometry the same photos decoded without a single wrong module. Refitting as marks are found, plus the residual shift for lens distortion, brought blurred, tilted and occluded conditions to 30 of 30 photos in a sweep where they had been 5 to 28 of 30. Extreme points along the diagonals only find the corners of an upright square; at rotations near 45° the axis extremes are the corners, and with both candidates every rotation in 5° steps decodes.


## D18 — Test inputs sized to the code (2026-12-20)

**Decision:** the version 10 robustness gates carry a 120-byte payload, and the real-photo kit picks the largest portrait that fits each page's level and version limit (64, 56 or 48 pixels square, then grayscale), recording the choice next to the expected payload hash.

**Rationale:** a version 10 code holds 255 bytes at the Medium level and 131 at High, so one 120-byte payload runs unchanged through every level. A typical 64 × 64 color portrait compresses to about 7.9 KB, more than version 65 holds at Medium (6,812 bytes), so a fixed portrait size would make the kit fail for ordinary photos rather than test the decoder.

## D19 — Real-photo fixtures after the browser demo (2026-12-21)

**Decision:** the regression fixtures made from phone photos of the printed test kit are added after the browser demo instead of before it. They remain a requirement for the first crates.io release.

**Rationale:** the photos need printed pages, and printing was not possible when the demo work was ready to start. The demo does not change the decoder, so building it first loses nothing, and every robustness claim in the release still rests on both the synthetic gates and the real photos.

## D20 — Bent paper at the code's edge, and a second try without erasures (2026-12-25)

**Decision:** modules beyond the outermost alignment marks use the homography of the nearest cell instead of the global one. A lattice point without a mark (under a corner marker, or not found) takes the global prediction shifted by the residual of the nearest known position, corner markers included. If decoding with erasures fails, the same bits are decoded once more without erasures.

**Rationale:** photos of the printed kit showed what the simulator, which only warps flat codes, could not. A sheet of paper is never quite flat, and the error of one global homography gathered in the outer modules, up to 26 % wrong in places, where the format word lives too. The markers' measured positions fix the corners. In a slightly blurred photo, 15 % of the modules were marked unreliable although 0.1 % were wrong, so the erasures alone used up the parity. The second try is still verified by Reed–Solomon decoding and the CRC-32. Four of the six photos failed before these changes; all six decode now, and the synthetic results are unchanged or slightly better.
