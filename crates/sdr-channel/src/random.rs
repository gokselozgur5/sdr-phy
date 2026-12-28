//! Replayable 64-bit words for offline simulation.

use sdr_dsp::PhyError;
use std::f64::consts::TAU;

fn open_unit(word: u64) -> f64 {
    ((word >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
}

/// A Xoshiro256StarStar stream for deterministic simulation.
#[derive(Clone)]
pub struct RandomSource {
    seed: u64,
    state: [u64; 4],
}

impl RandomSource {
    /// Expands the seed into four state words using successive SplitMix64 outputs.
    /// Zero follows the same expansion as every other seed.
    pub fn new(seed: u64) -> Self {
        let mut splitmix_state = seed;
        let state = std::array::from_fn(|_| {
            splitmix_state = splitmix_state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut word = splitmix_state;
            word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            word ^ (word >> 31)
        });
        Self { seed, state }
    }

    /// Returns the next raw word and advances the stream by one position.
    pub fn next_u64(&mut self) -> u64 {
        let state = &mut self.state;
        let result = state[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let shifted = state[1] << 17;

        state[2] ^= state[0];
        state[3] ^= state[1];
        state[1] ^= state[2];
        state[0] ^= state[3];
        state[2] ^= shifted;
        state[3] = state[3].rotate_left(45);

        result
    }

    /// Box-Muller radius and angle from two words, radius first.
    fn gaussian_polar(&mut self) -> (f64, f64) {
        let radius = (-2.0 * open_unit(self.next_u64()).ln()).sqrt();
        (radius, TAU * open_unit(self.next_u64()))
    }

    /// Two independent standard normal values.
    pub(crate) fn gaussian_pair(&mut self) -> (f64, f64) {
        let (radius, angle) = self.gaussian_polar();
        let (sin, cos) = angle.sin_cos();
        (radius * cos, radius * sin)
    }

    /// One standard normal value; its last bit may differ from the pair's first.
    pub(crate) fn gaussian(&mut self) -> f64 {
        let (radius, angle) = self.gaussian_polar();
        radius * angle.cos()
    }

    /// Restarts the stream at its original seed.
    pub fn reset(&mut self) {
        *self = Self::new(self.seed);
    }

    /// Writes `count` consecutive words and returns the number written.
    ///
    /// Only the first `count` elements are written. A zero count leaves
    /// both the output and the stream unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::BufferTooSmall`] if the output is too short,
    /// leaving both the output and the stream unchanged.
    pub fn fill(&mut self, count: usize, output: &mut [u64]) -> Result<usize, PhyError> {
        let provided = output.len();
        let samples = output.get_mut(..count).ok_or(PhyError::BufferTooSmall {
            required: count,
            provided,
        })?;
        for sample in samples {
            *sample = self.next_u64();
        }
        Ok(count)
    }
}
