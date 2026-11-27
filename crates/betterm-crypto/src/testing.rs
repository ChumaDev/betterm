//! Test-only helpers. The crate has no test dependency beyond the standard library, so the
//! randomized tests draw from this fixed-seed generator. Nothing here is compiled into a release build.

/// SplitMix64. A fixed seed makes every randomized test repeat the same cases.
///
/// This generator is for test inputs only. It is not a source of keys, nonces, or salts.
pub(crate) struct SplitMix64(u64);

impl SplitMix64 {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Fills `out` with generator output.
    pub(crate) fn fill(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(8) {
            let bytes = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }

    /// Returns a value in `0..bound`.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        let value = self.next_u64() % (bound as u64);
        usize::try_from(value).unwrap_or(0)
    }
}

/// Decodes a hex string with optional whitespace into bytes. Panics on malformed input, which is a
/// bug in a test vector.
pub(crate) fn hex(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    assert_eq!(
        digits.len() % 2,
        0,
        "hex string has an odd number of digits"
    );
    digits
        .chunks(2)
        .map(|pair| {
            let text = core::str::from_utf8(pair).expect("ASCII hex digits");
            u8::from_str_radix(text, 16).expect("hex digit")
        })
        .collect()
}
