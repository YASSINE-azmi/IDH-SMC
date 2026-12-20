//! Context-adaptive binary arithmetic coding (the paper's section 3.3).
//!
//! A range coder in the style of LZMA: a 32-bit range, a 64-bit low with carry
//! propagation, and 12-bit adaptive probabilities. Everything is integer
//! arithmetic, so encoder and decoder agree bit for bit on every platform.
// Consumed by the image codec in this group.
#![cfg_attr(not(test), allow(dead_code))]

const PROB_BITS: u32 = 12;
const PROB_ONE: u16 = 1 << PROB_BITS;
const ADAPT_SHIFT: u32 = 5;
const TOP: u32 = 1 << 24;

/// An adaptive probability that the next bit is 0, in units of 1/4096.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Context(u16);

impl Context {
    /// A context with no knowledge yet: probability ½.
    pub(crate) const fn new() -> Self {
        Self(PROB_ONE / 2)
    }

    fn update(&mut self, bit: bool) {
        if bit {
            self.0 -= self.0 >> ADAPT_SHIFT;
        } else {
            self.0 += (PROB_ONE - self.0) >> ADAPT_SHIFT;
        }
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

/// Writes bits into a compressed byte stream.
pub(crate) struct ArithEncoder {
    low: u64,
    range: u32,
    cache: u8,
    cache_size: u64,
    out: Vec<u8>,
}

impl ArithEncoder {
    /// An empty encoder.
    pub(crate) fn new() -> Self {
        Self {
            low: 0,
            range: u32::MAX,
            cache: 0,
            cache_size: 1,
            out: Vec::new(),
        }
    }

    /// Encodes `bit` with the adaptive probability `ctx`, then updates `ctx`.
    pub(crate) fn encode(&mut self, ctx: &mut Context, bit: bool) {
        let bound = (self.range >> PROB_BITS) * u32::from(ctx.0);
        if bit {
            self.low += u64::from(bound);
            self.range -= bound;
        } else {
            self.range = bound;
        }
        ctx.update(bit);
        self.normalize();
    }

    /// Encodes `bit` with a fixed probability of ½ (no context).
    pub(crate) fn encode_bypass(&mut self, bit: bool) {
        self.range >>= 1;
        if bit {
            self.low += u64::from(self.range);
        }
        self.normalize();
    }

    /// Flushes the remaining state and returns the stream.
    pub(crate) fn finish(mut self) -> Vec<u8> {
        for _ in 0..5 {
            self.shift_low();
        }
        self.out
    }

    fn normalize(&mut self) {
        while self.range < TOP {
            self.range <<= 8;
            self.shift_low();
        }
    }

    /// Emits the top byte of `low`, resolving any pending carry into the
    /// buffered `0xFF` bytes.
    fn shift_low(&mut self) {
        if (self.low as u32) < 0xFF00_0000 || (self.low >> 32) != 0 {
            let carry = (self.low >> 32) as u8;
            let mut byte = self.cache;
            loop {
                self.out.push(byte.wrapping_add(carry));
                byte = 0xFF;
                self.cache_size -= 1;
                if self.cache_size == 0 {
                    break;
                }
            }
            self.cache = (self.low >> 24) as u8;
        }
        self.cache_size += 1;
        self.low = (self.low & 0x00FF_FFFF) << 8;
    }
}

/// Reads bits back out of a stream made by [`ArithEncoder`].
///
/// Reading past the end yields zero bytes, so a truncated or corrupt stream
/// produces garbage bits but never panics.
pub(crate) struct ArithDecoder<'a> {
    data: &'a [u8],
    pos: usize,
    code: u32,
    range: u32,
}

impl<'a> ArithDecoder<'a> {
    /// A decoder positioned at the start of `data`.
    pub(crate) fn new(data: &'a [u8]) -> Self {
        let mut d = Self {
            data,
            pos: 0,
            code: 0,
            range: u32::MAX,
        };
        for _ in 0..5 {
            d.code = (d.code << 8) | u32::from(d.next_byte());
        }
        d
    }

    /// Decodes one bit with the adaptive probability `ctx`, then updates `ctx`.
    pub(crate) fn decode(&mut self, ctx: &mut Context) -> bool {
        let bound = (self.range >> PROB_BITS) * u32::from(ctx.0);
        let bit = self.code >= bound;
        if bit {
            self.code -= bound;
            self.range -= bound;
        } else {
            self.range = bound;
        }
        ctx.update(bit);
        self.normalize();
        bit
    }

    /// Decodes one bit with a fixed probability of ½.
    pub(crate) fn decode_bypass(&mut self) -> bool {
        self.range >>= 1;
        let bit = self.code >= self.range;
        if bit {
            self.code -= self.range;
        }
        self.normalize();
        bit
    }

    fn next_byte(&mut self) -> u8 {
        let b = self.data.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        b
    }

    fn normalize(&mut self) {
        while self.range < TOP {
            self.range <<= 8;
            self.code = (self.code << 8) | u32::from(self.next_byte());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn round_trip(bits in prop::collection::vec(any::<bool>(), 0..5000), nctx in 1usize..8) {
            let mut cs = vec![Context::new(); nctx];
            let mut e = ArithEncoder::new();
            for (i, &b) in bits.iter().enumerate() {
                if i % 7 == 0 { e.encode_bypass(b) } else { e.encode(&mut cs[i % nctx], b) }
            }
            let data = e.finish();
            let mut cs = vec![Context::new(); nctx];
            let mut d = ArithDecoder::new(&data);
            for (i, &b) in bits.iter().enumerate() {
                let got = if i % 7 == 0 { d.decode_bypass() } else { d.decode(&mut cs[i % nctx]) };
                prop_assert_eq!(got, b, "bit {}", i);
            }
        }

        #[test]
        fn garbage_never_panics(data in prop::collection::vec(any::<u8>(), 0..64)) {
            let mut c = Context::new();
            let mut d = ArithDecoder::new(&data);
            for i in 0..1000 {
                if i % 3 == 0 { d.decode_bypass(); } else { d.decode(&mut c); }
            }
        }
    }

    #[test]
    fn skewed_source_compresses() {
        let mut c = Context::new();
        let mut e = ArithEncoder::new();
        for i in 0..10_000 {
            e.encode(&mut c, i % 100 == 0);
        }
        let len = e.finish().len();
        assert!(len < 150, "{len} bytes");
    }

    #[test]
    fn long_runs_of_ones_propagate_carries() {
        // Highly probable 1-bits push `low` up and exercise the carry path.
        let mut c = Context::new();
        let mut e = ArithEncoder::new();
        let bits: Vec<bool> = (0..20_000).map(|i| i % 997 != 0).collect();
        for &b in &bits {
            e.encode(&mut c, b);
        }
        let data = e.finish();
        let mut c = Context::new();
        let mut d = ArithDecoder::new(&data);
        assert!(bits.iter().all(|&b| d.decode(&mut c) == b));
    }
}
