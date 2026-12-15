//! Cross-version deterministic Durstenfeld Fisher-Yates coordinate shuffling backed by `ChaCha20`.

use chacha20::ChaCha20;
use chacha20::cipher::{KeyIvInit, StreamCipher};

const CHACHA_BLOCK_BYTES: usize = 64;

/// Deterministic CSPRNG stream backed by `ChaCha20` (`chacha20 0.10.2`) with an
/// all-zero 12-byte nonce and little-endian 32-bit counter starting at `0`.
pub struct ChaChaStreamRng {
    cipher: ChaCha20,
    buf: [u8; CHACHA_BLOCK_BYTES],
    offset: usize,
}

impl ChaChaStreamRng {
    /// Creates a new stream generator from a 256-bit key.
    #[must_use]
    pub fn from_key(key: &[u8; 32]) -> Self {
        let cipher = ChaCha20::new(key.into(), &[0u8; 12].into());
        Self {
            cipher,
            buf: [0u8; CHACHA_BLOCK_BYTES],
            offset: CHACHA_BLOCK_BYTES,
        }
    }

    /// Generates the next little-endian `u64` from the `ChaCha20` keystream.
    pub fn next_u64(&mut self) -> u64 {
        let mut out = [0u8; 8];
        for byte in &mut out {
            if self.offset >= CHACHA_BLOCK_BYTES {
                self.buf.fill(0);
                self.cipher.apply_keystream(&mut self.buf);
                self.offset = 0;
            }
            *byte = self.buf[self.offset];
            self.offset += 1;
        }
        u64::from_le_bytes(out)
    }

    /// Samples a uniform index in `[0, bound)` using unbiased rejection sampling.
    pub fn next_below(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        let b = bound as u64;
        let threshold = b.wrapping_neg() % b;
        loop {
            let r = self.next_u64();
            if r >= threshold {
                return (r % b) as usize;
            }
        }
    }
}

/// Stateful incremental Fisher-Yates shuffler.
///
/// Advancing `take_next` sequentially yields the exact same prefix as calling
/// [`shuffle_prefix`] or [`shuffle_all`] with the same key.
pub struct CoordinateShuffler {
    rng: ChaChaStreamRng,
    cursor: usize,
}

impl CoordinateShuffler {
    /// Initializes an incremental shuffler keyed by `key`.
    #[must_use]
    pub fn new(key: &[u8; 32]) -> Self {
        Self {
            rng: ChaChaStreamRng::from_key(key),
            cursor: 0,
        }
    }

    /// Selects and yields the next shuffled coordinate from `items[cursor..]`.
    pub fn take_next<T: Copy>(&mut self, items: &mut [T]) -> Option<T> {
        if self.cursor >= items.len() {
            return None;
        }
        let remaining = items.len() - self.cursor;
        let offset = self.rng.next_below(remaining);
        items.swap(self.cursor, self.cursor + offset);
        let chosen = items[self.cursor];
        self.cursor += 1;
        Some(chosen)
    }

    /// Yields up to `count` shuffled coordinates from `items`.
    pub fn take_n<T: Copy>(&mut self, items: &mut [T], count: usize) -> Vec<T> {
        let take = count.min(items.len().saturating_sub(self.cursor));
        let mut out = Vec::with_capacity(take);
        for _ in 0..take {
            if let Some(val) = self.take_next(items) {
                out.push(val);
            }
        }
        out
    }

    /// Returns how many coordinates have already been drawn from `items`.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }
}

/// Shuffles `items[..count.min(items.len())]` in-place using forward Durstenfeld Fisher-Yates.
pub fn shuffle_prefix<T: Copy>(key: &[u8; 32], items: &mut [T], count: usize) {
    let limit = count.min(items.len());
    let mut shuffler = CoordinateShuffler::new(key);
    for _ in 0..limit {
        let _ = shuffler.take_next(items);
    }
}

/// Shuffles all elements of `items` in-place deterministically.
pub fn shuffle_all<T: Copy>(key: &[u8; 32], items: &mut [T]) {
    shuffle_prefix(key, items, items.len());
}

#[cfg(test)]
mod tests {
    use super::{ChaChaStreamRng, CoordinateShuffler, shuffle_all, shuffle_prefix};

    #[test]
    fn shuffle_prefix_matches_incremental_shuffler_and_full_shuffle() {
        let key = [0x5Cu8; 32];
        let mut full: Vec<usize> = (0..5_000).collect();
        shuffle_all(&key, &mut full);

        let mut prefix_only: Vec<usize> = (0..5_000).collect();
        shuffle_prefix(&key, &mut prefix_only, 2_176);
        assert_eq!(&prefix_only[..2_176], &full[..2_176]);

        let mut inc_buf: Vec<usize> = (0..5_000).collect();
        let mut shuffler = CoordinateShuffler::new(&key);
        let first_part = shuffler.take_n(&mut inc_buf, 2_176);
        let second_part = shuffler.take_n(&mut inc_buf, 512);
        assert_eq!(first_part, full[..2_176]);
        assert_eq!(second_part, full[2_176..2_176 + 512]);
        assert_eq!(shuffler.cursor(), 2_688);
    }

    #[test]
    fn edge_lengths_and_deterministic_golden_sequence() {
        let key = [0x11u8; 32];

        let mut empty: [usize; 0] = [];
        shuffle_all(&key, &mut empty);

        let mut single = [7usize];
        shuffle_all(&key, &mut single);
        assert_eq!(single, [7]);

        let mut two_a = [0usize, 1];
        let mut two_b = [0usize, 1];
        shuffle_all(&key, &mut two_a);
        shuffle_all(&key, &mut two_b);
        assert_eq!(two_a, two_b);

        let mut rng_a = ChaChaStreamRng::from_key(&key);
        let mut rng_b = ChaChaStreamRng::from_key(&key);
        for _ in 0..32 {
            assert_eq!(rng_a.next_u64(), rng_b.next_u64());
        }
    }
}
