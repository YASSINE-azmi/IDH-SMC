# IDH-SMC format specification

**Status:** draft. Sections are filled in as each part of the format is implemented. This document is normative: the encoder and decoder follow it exactly, and golden test vectors pin it.

## 1. Versions and size

A code has a version *V* from 1 to 80 and is *S* = 21 + 4·(*V* − 1) modules on a side (21 to 337). Coordinates are (x, y) with x growing to the right and y growing down, both in 0…*S*−1. A module is dark (1) or light (0). Each version has a fixed layout: the *reserved* modules of §2–§5 and the *data* modules of §6. The fiducial scale is *f* = 1 for *V* ≤ 40 and *f* = 2 for *V* > 40.

## 2. Fiducials

Three markers sit in the top-left, top-right and bottom-left corners, with their top-left modules at (0, 0), (*S* − 6*f*, 0) and (0, *S* − 6*f*). A marker is 6×6 *cells* of *f*×*f* modules: the outer ring of cells is dark, and the inner 4×4 cells show an identifier, where bit *r*·4 + *c* (counting from the least significant bit) is the cell in inner row *r*, column *c*, 1 = dark.

| Scale | Top-left | Top-right | Bottom-left |
|---|---|---|---|
| *f* = 1 | `0x003F` | `0x00F3` | `0x015B` |
| *f* = 2 | `0x0167` | `0x017D` | `0x019D` |

Every identifier differs from every other, and from every rotation or reflection of any of them (itself included, except the identity), in at least 3 of its 16 cells. Each marker's reserved region is a 7*f*×7*f* square, the marker plus a light separator *f* modules wide on its two sides facing the inside of the code: *x* < 7*f*, *y* < 7*f* (top-left), *x* ≥ *S* − 7*f*, *y* < 7*f* (top-right) and *x* < 7*f*, *y* ≥ *S* − 7*f* (bottom-left).

## 3. Timing tracks

With *t* = 6*f* − 1 (the last row and column of the top-left marker), the modules (*i*, *t*) and (*t*, *i*) for 7*f* + 1 ≤ *i* < *S* − 7*f* are reserved and dark when *i* is even.

## 4. Alignment marks

Versions 7 and up have 5×5 alignment marks: a dark outer ring, a light middle ring and a dark center. Their centers lie on a grid whose coordinates on each axis are *c*ᵢ = *a* + ⌊(*i*·(*b* − *a*) + ⌊(*n* − 1)/2⌋) / (*n* − 1)⌋ for *i* = 0…*n*−1, where *a* = 6*f* + 2, *b* = *S* − 7 and *n* = ⌈(*b* − *a*) / 28⌉ + 1 (so neighbors are at most 28 modules apart). Every pair (*c*ₓ, *c*ᵧ) is considered, row by row from the top and left to right; a mark is placed only if its whole 5×5 area is still unreserved after §2, §3 and §5, and placed marks become reserved.

## 5. Format information

Fifteen format bits (§7) are stored twice. With *r* = 7*f*, copy 0 takes, in bit order 0…14, the modules (0, *r*), (1, *r*), …, (*r*, *r*) and then (*r*, *r* − 1), (*r*, *r* − 2), … until 15 modules are used. Copy 1 takes (*S* − 1, *r*), (*S* − 2, *r*), …, (*S* − 8, *r*) for bits 0–7, then (*r*, *S* − 1), (*r*, *S* − 2), …, (*r*, *S* − 7) for bits 8–14. These modules are reserved before the alignment marks of §4.

## 6. Data placement

All modules not reserved by §2–§5 carry data, in this order:

1. Complete blocks: divide the grid into 4×4 blocks with top-left corners (4·*bx*, 4·*by*) for 0 ≤ *bx*, *by* < ⌊*S*/4⌋. Walk the block grid in Hilbert order (§9.4, with *k* = log₂ of the smallest power of two ≥ ⌊*S*/4⌋, skipping blocks outside the grid). Each block whose 16 modules are all unreserved contributes them row by row, left to right.
2. Leftovers: every remaining unreserved module, in the order of a Hilbert walk of the module grid (§9.4, with *k* = log₂ of the smallest power of two ≥ *S*, skipping positions outside the grid).

Data bit *j* goes to the *j*-th module of this order; the codeword's 16-bit symbols fill the order symbol by symbol (§8), so each symbol in a complete block occupies exactly that block.

## 7. Format word and masking

**Format word.** Five data bits: the error-correction level in bits 4–3 (`0` Low, 10 % parity; `1` Medium, 25 %; `2` Quartile, 40 %; `3` High, 60 %) and the mask number 0–7 in bits 2–0. The 15-bit word is the data bits shifted left by 10, plus the remainder of that value divided by the BCH generator x¹⁰ + x⁸ + x⁵ + x⁴ + x² + x + 1 (`0x537`) over GF(2), all XORed with `0x5412`. Bit *k* of the word (0 = least significant) goes to position *k* of each copy in §5, 1 = dark. Valid words are at least 7 bits apart; a decoder takes the valid word nearest to each copy if it is at most 3 bits away. If both copies decode to different values, the code is rejected; if only one decodes, it is used.

**Masks.** For a data module in row *i* = y and column *j* = x, mask *m* flips the module when its condition holds (the paper's equations 25–32):

| *m* | Condition |
|---|---|
| 0 | (*i* + *j*) mod 2 = 0 |
| 1 | *i* mod 2 = 0 |
| 2 | *j* mod 3 = 0 |
| 3 | (*i* + *j*) mod 3 = 0 |
| 4 | (⌊*i*/2⌋ + ⌊*j*/3⌋) mod 2 = 0 |
| 5 | (*i*·*j*) mod 2 + (*i*·*j*) mod 3 = 0 |
| 6 | ((*i*·*j*) mod 2 + (*i*·*j*) mod 3) mod 2 = 0 |
| 7 | ((*i* + *j*) mod 2 + (*i*·*j*) mod 3) mod 2 = 0 |

Masks apply to data modules only. The encoder tries all eight on the complete matrix (function patterns and format bits included) and keeps the one with the lowest penalty N1 + N2 + N3 + N4, the lowest mask number on a tie:

- N1: each horizontal or vertical run of *r* ≥ 5 modules of one color adds 3 + (*r* − 5);
- N2: each 2×2 block of one color adds 3 (overlapping blocks count separately);
- N3: each 6*f*×6*f* window whose four edges are entirely dark — the shape a detector looks for — adds 40, not counting the 3 real markers (the count minus 3, at least 0);
- N4: 10 × |*p* − 50|, where *p* = ⌊100 × dark modules / all modules⌋.

The choice only affects robustness: a decoder reads the mask from the format word.


## 8. Header and payload

**Symbol budget.** A version holds *B* data modules (§6) and *T* = ⌊*B* / 16⌋ symbols of 16 bits. At an error-correction level with parity share *q* % (§7), the codeword has *P* = ⌊(*T*·*q* + 50) / 100⌋ parity symbols and *T* − *P* data symbols, so it carries 2·(*T* − *P*) data bytes. The *B* − 16·*T* modules left over at the end of the data order are 0 before masking.

**Data bytes.** An 11-byte header, then the payload, then zero bytes up to 2·(*T* − *P*):

| Offset | Size | Field |
|---|---|---|
| 0 | 1 | format version, `1` |
| 1 | 1 | payload kind: `0` bytes, `1` image (§9) |
| 2 | 1 | flags, reserved: must be `0` |
| 3 | 4 | payload length *L* in bytes (little-endian) |
| 7 | 4 | CRC-32 (ISO-HDLC) of the payload (little-endian) |
| 11 | *L* | payload |

**Codeword.** Data bytes pair into symbols big-endian (byte 2*k* is the high byte of symbol *k*). The *P* parity symbols are the Reed–Solomon remainder over GF(2¹⁶) (polynomial x¹⁶ + x¹² + x³ + x + 1, generator ∏ (x − αʲ) for 0 ≤ *j* < *P*, α = 2) with the first data symbol as the highest-degree coefficient. In polynomial form, codeword symbol *i* (0 ≤ *i* < *T*) is the coefficient of x^(*T*−1−*i*): the data symbols followed by the parity symbols, which are the coefficients of the remainder of (data polynomial)·x^*P* divided by the generator, from the highest degree down. The whole codeword polynomial is a multiple of the generator. Symbol bits are placed most significant bit first along the data order of §6, then the mask of §7 is applied and the format word written.

**Encoder version choice.** The smallest version, up to an optional maximum, whose 2·(*T* − *P*) is at least 11 + *L*; or a fixed version if one is requested.

**Decoding.** Read the format word (§7), read and unmask the data modules, rebuild the *T* symbols, correct them with errors-and-erasures Reed–Solomon decoding (a symbol is an erasure when any of its modules was unreadable), then check the header: format version 1, a known kind, flags 0, *L* ≤ 2·(*T* − *P*) − 11, and the CRC-32. Any failure rejects the code.


## 9. Image payload

An image payload is a 17-byte header followed by one arithmetic-coded stream. Multi-byte integers are little-endian. This section is self-contained: a decoder can be written from it alone.

### 9.1 Header

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | magic `IDHI` |
| 4 | 1 | coder version, `1` |
| 5 | 2 | width *W* in pixels, 1–4096 |
| 7 | 2 | height *H* in pixels, 1–4096 |
| 9 | 1 | channels: `1` (gray) or `3` (RGB) |
| 10 | 1 | flags: bit 0 = reversible color transform (allowed only with 3 channels); other bits must be 0 |
| 11 | 1 | wavelet levels *L*, at most the level rule of 9.3 for *W*×*H* |
| 12 | 1 | scan order: `0` raster, `1` Morton, `2` Hilbert |
| 13 | 4 | CRC-32 (ISO-HDLC: reflected polynomial `0xEDB88320`, initial value and final XOR `0xFFFFFFFF`) of the original pixel bytes |

A decoder rejects a header with any other value. It also rejects a payload whose coefficient stream is shorter than ⌈*W*·*H*·channels / 1024⌉ bytes (that is, more than 1024 samples per stream byte): a valid stream costs at least about 0.011 bit per coefficient, so such a claim can't be genuine.

### 9.2 Planes

Pixels are row-major without padding. A gray image has one plane. An RGB image has three planes: with the color transform, Y = ⌊(R + 2G + B) / 4⌋, Cb = B − G, Cr = R − G (inverse: G = Y − ⌊(Cb + Cr) / 4⌋, R = Cr + G, B = Cb + G); without it, R, G, B. Planes are coded one after another in one stream, each with a fresh set of contexts. ⌊·⌋ is floor division (arithmetic shift right for divisions by 2 and 4).

### 9.3 Transform

Each plane gets *L* rounds of the CDF 5/3 integer lifting transform, first on every row, then on every column, of the current low-low band (starting with the whole *W*×*H* plane; after each round the low-low band is ⌈w/2⌉ × ⌈h/2⌉).

One-dimensional forward transform of a sequence *x* of length *n* ≥ 2 (a sequence of length 1 is left unchanged). Let *n*ₗ = ⌈n/2⌉ and *n*ₕ = ⌊n/2⌋:

- predict, for 0 ≤ i < *n*ₕ: d[i] = x[2i+1] − ⌊(x[2i] + x[2i+2]) / 2⌋, where x[2i+2] means x[2i] when 2i+2 = n;
- update, for 0 ≤ i < *n*ₗ: s[i] = x[2i] + ⌊(d[i−1] + d[i] + 2) / 4⌋, where d[−1] means d[0] and d[i] for i ≥ *n*ₕ means d[*n*ₕ−1];
- the output is s[0..*n*ₗ] followed by d[0..*n*ₕ].

The inverse undoes the update, then the predict, with the same rules. The 2D inverse runs the rounds in reverse (coarsest first) and, within a round, inverts the columns first and then the rows; lifting with floor division does not commute, so this order is required. Arithmetic is 32-bit two's complement with wrap-around (valid images never wrap).

Level rule (used by the encoder): start from (w, h) = (*W*, *H*); while w > 8 or h > 8, and fewer than 6 levels have been counted, set w = ⌈w/2⌉, h = ⌈h/2⌉ and count one level.

### 9.4 Subbands and scan order

Subbands are coded coarsest first: the final low-low band (top-left, size of the low-low band after *L* rounds), then for each round from the last (coarsest) to the first (finest), with *w*×*h* the low-low size at the start of that round, *w*ₗ = ⌈w/2⌉ and *h*ₗ = ⌈h/2⌉:

- HL: columns *w*ₗ…w−1, rows 0…*h*ₗ−1;
- LH: columns 0…*w*ₗ−1, rows *h*ₗ…h−1;
- HH: columns *w*ₗ…w−1, rows *h*ₗ…h−1.

Empty bands are skipped. Positions inside a band are band-local (x, y) and visited in the header's scan order:

- **raster:** row by row, left to right;
- **Morton** and **Hilbert:** let *k* = log₂ of the smallest power of two ≥ max(band width, band height, 1); walk d = 0 … 4ᵏ − 1 and skip positions outside the band. Morton takes x from the even bits of d and y from the odd bits. Hilbert maps d to (x, y) with the inverse of the paper's Algorithm 1 on a 2ᵏ × 2ᵏ grid (the base case visits (0,0), (0,1), (1,1), (1,0)); the crate exposes it as `scan::hilbert_point`. Exactly:

  ```text
  x = 0; y = 0; t = d
  for s = 1, 2, 4, …, 2^(k−1):
      rx = 1 & (t >> 1)
      ry = 1 & (t XOR rx)
      if ry = 0:
          if rx = 1: x = s − 1 − x; y = s − 1 − y
          swap x and y
      x = x + s·rx; y = y + s·ry
      t = t >> 2
  ```

### 9.5 Coefficients and contexts

Each plane has 7 context *kinds*: kinds 0–5 are HL, LH, HH at the finest round (kinds 0, 2, 4) or at any coarser round (kinds 1, 3, 5); kind 6 is the low-low band. Every kind has 4 *zero* contexts and 14 *magnitude* contexts; all start at probability ½.

For each position, in scan order, the coder keeps per band: the coded magnitude (the absolute value of the value actually coded) and the reconstructed coefficient, both initially absent.

- **Low-low prediction:** the value coded is the residual r = c − p, where p is the floor mean (rounded toward −∞) of the reconstructed coefficients of the already-coded 4-neighbors (left, right, up, down, inside the band), or 0 if there are none.
- **Bucket:** the sum of the coded magnitudes of the already-coded 8-neighbors inside the band, mapped to 0 (sum 0), 1 (1–2), 2 (3–8) or 3 (9 and more). In the low-low band the coded magnitudes are residual magnitudes.
- **Value v** (the coefficient, or the low-low residual):
  1. the zero flag with context zero[kind][bucket]: bit 1 if v ≠ 0; if 0, the value is 0 and coding stops;
  2. the sign as a bypass bit: 1 = negative;
  3. m = |v| − 1 in unary over magnitude[kind][0…13]: bin i is 1 if m > i, and coding of the unary part stops at the first 0;
  4. if all 14 bins are 1: m − 14 in Exp-Golomb order 0 with bypass bits: *n* zero bits, then the *n* + 1 bits of (m − 14) + 1, most significant first, where *n* = ⌊log₂((m − 14) + 1)⌋. A decoder rejects *n* > 24.

### 9.6 Arithmetic coder

A binary range coder with a 32-bit range, a 64-bit low with carry propagation, and probabilities *p* = P(bit = 0) in units of 1/4096.

- Encode a bit with context *p*: bound = (range >> 12) × *p*. Bit 0: range = bound. Bit 1: low += bound, range −= bound. Then update the context: after a 1, *p* −= *p* >> 5; after a 0, *p* += (4096 − *p*) >> 5.
- Bypass bit: range >>= 1; for a 1, low += range.
- After every bit, while range < 2²⁴: range <<= 8 and shift low.
- Shift low (LZMA style). The encoder keeps a *cache* byte and a counter *pending* (bytes held back: the cache plus any `0xFF` bytes after it). If (low mod 2³²) < `0xFF000000` or low ≥ 2³²: let carry = low >> 32 (0 or 1); output (cache + carry) mod 256, then *pending* − 1 bytes of (`0xFF` + carry) mod 256; set cache = (low >> 24) mod 256 and *pending* = 0. In every case, then increment *pending* and set low = (low mod 2²⁴) << 8.
- The encoder starts with low = 0, range = `0xFFFFFFFF`, cache = 0 and *pending* = 1, so the stream always begins with a 0 byte. At the end it performs shift low 5 times.
- The decoder starts with range = `0xFFFFFFFF` and code = the first 5 stream bytes, big-endian (the leading byte shifts out). Decode a bit: bound = (range >> 12) × *p*; the bit is 1 if code ≥ bound (then code −= bound, range −= bound), otherwise range = bound; update *p* as above. Bypass: range >>= 1; the bit is 1 if code ≥ range (then code −= range). Renormalize like the encoder, shifting the next stream byte into code. Bytes past the end of the stream read as 0.

### 9.7 Decoding and verification

After the inverse transform (and inverse color transform), every sample must lie in 0–255, and the CRC-32 of the reconstructed pixel bytes must equal the header's; otherwise the payload is rejected.

### 9.8 Example

The 2×2 gray image with pixels 0, 64, 128, 255 (row-major), compressed with the default settings (no levels, Hilbert scan), is these 32 bytes:

```text
49 44 48 49 01 02 00 02 00 01 00 00 02 1a 25 5f 47 00 60 ff 7d 98 b6 52 1e ac 67 b1 32 77 bc b0
```

## 10. Rendering

A matrix of side *S* is drawn with a light quiet zone of *q* modules on every side (4 recommended) and *p* pixels per module, as a square image of side (*S* + 2*q*)·*p*. Dark modules use the dark gray level and everything else the light one. Printed codes should keep the quiet zone clear.
