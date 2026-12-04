//! The seeded generator of the simulation and the host bodies it makes. Test code only.
//!
//! The generator is the xorshift of `merge/tests.rs`, so a case replays from its seed.

use crate::vault::tests::secret;
use crate::{Host, HostAuth, ItemId};

pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub(super) fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A value in `0..bound`. `bound` is at least one.
    pub(super) fn below(&mut self, bound: usize) -> usize {
        (self.next_u64() % bound as u64) as usize
    }

    /// True in `percent` cases out of a hundred.
    pub(super) fn chance(&mut self, percent: u64) -> bool {
        self.next_u64() % 100 < percent
    }
}

/// Fisher-Yates shuffle with the case's generator.
pub(super) fn shuffle<T>(rng: &mut Rng, items: &mut [T]) {
    for i in (1..items.len()).rev() {
        let j = rng.below(i + 1);
        items.swap(i, j);
    }
}

/// A host with random content, under the item id `id`.
pub(super) fn random_host(rng: &mut Rng, id: ItemId) -> Host {
    let tags = (0..rng.below(3)).map(|_| word(rng)).collect();
    let port = u16::try_from(rng.below(65_536)).expect("below 65536");
    Host {
        id,
        name: word(rng),
        group: None,
        hostname: format!("{}.example.test", word(rng)),
        port,
        username: Some(word(rng)),
        tags,
        auth: HostAuth::Password(secret(&word(rng))),
    }
}

/// The same host on every device. Concurrent puts of it are forks with identical bodies, which settle on accept.
pub(super) fn canonical_host(id: ItemId) -> Host {
    Host {
        id,
        name: "canonical".to_owned(),
        group: None,
        hostname: "canonical.example.test".to_owned(),
        port: 22,
        username: Some("deploy".to_owned()),
        tags: Vec::new(),
        auth: HostAuth::Password(secret("canonical-password")),
    }
}

/// Text of one to eight letters from a small alphabet, so that some bodies repeat.
fn word(rng: &mut Rng) -> String {
    const LETTERS: &[u8] = b"abcdefgh";
    let len = 1 + rng.below(8);
    (0..len)
        .map(|_| char::from(LETTERS[rng.below(LETTERS.len())]))
        .collect()
}
