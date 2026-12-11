//! The hash the interner looks a type up by. The standard one is made to stand up
//! to keys chosen to collide, which the types of a program are not, and it is slow
//! for that; this one multiplies and rotates a word at a time.

use std::hash::{BuildHasherDefault, Hasher};

/// What a word is multiplied by: an odd number whose bits are well spread.
const SEED: u64 = 0x517c_c1b7_2722_0a95;

/// A hasher of words: each is folded into what came before by a rotation, an
/// exclusive or, and a multiplication.
#[derive(Debug, Default, Clone, Copy)]
pub struct WordHasher(u64);

impl WordHasher {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(SEED);
    }
}

impl Hasher for WordHasher {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.add(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }

    fn write_u64(&mut self, value: u64) {
        self.add(value);
    }

    fn write_usize(&mut self, value: usize) {
        self.add(u64::try_from(value).unwrap_or(u64::MAX));
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// Makes a [`WordHasher`] for each key.
pub type WordHash = BuildHasherDefault<WordHasher>;
