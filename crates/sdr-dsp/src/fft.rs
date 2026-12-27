use crate::{DspBlock, Iq32, PhyError};
use core::f64::consts::TAU;

/// A fixed-length mixed-radix FFT or inverse FFT of `Iq32` samples.
pub struct Fft {
    len: usize,
    inverse: bool,
    twiddles: Vec<Iq32>,
}

impl Fft {
    fn validate_len(len: usize) -> Result<(), PhyError> {
        if len == 0 || !len.is_power_of_two() {
            Err(PhyError::InvalidParameter("length"))
        } else {
            Ok(())
        }
    }

    // No butterfly needs a power at or beyond three quarters of a turn.
    fn plan(len: usize, inverse: bool) -> Result<Self, PhyError> {
        Self::validate_len(len)?;
        let count = len / 4 * 3;
        let mut twiddles = Vec::new();
        twiddles
            .try_reserve_exact(count)
            .map_err(|_| PhyError::InvalidParameter("length"))?;
        let step = if inverse { TAU } else { -TAU } / len as f64;
        twiddles.extend((0..count).map(|power| Self::twiddle(step * power as f64)));
        Ok(Self {
            len,
            inverse,
            twiddles,
        })
    }

    /// Builds a forward transform of `len` samples.
    /// Returns an invalid length error if its twiddle table cannot be allocated.
    pub fn new(len: usize) -> Result<Self, PhyError> {
        Self::plan(len, false)
    }

    /// Builds an inverse transform that scales by `1 / len`.
    pub fn inverse(len: usize) -> Result<Self, PhyError> {
        Self::plan(len, true)
    }

    fn bit_reverse(index: usize, bits: u32) -> usize {
        if bits == 0 {
            0
        } else {
            index.reverse_bits() >> (usize::BITS - bits)
        }
    }

    fn rearrange(&self, samples: &mut [Iq32]) {
        let bits = self.len.trailing_zeros();
        for index in 0..self.len {
            let swapped = Self::bit_reverse(index, bits);
            if index < swapped {
                samples.swap(index, swapped);
            }
        }
    }

    fn difference(lhs: Iq32, rhs: Iq32) -> Iq32 {
        Iq32 {
            re: lhs.re - rhs.re,
            im: lhs.im - rhs.im,
        }
    }

    fn twiddle(angle: f64) -> Iq32 {
        let (sin, cos) = angle.sin_cos();
        Iq32 {
            re: cos as f32,
            im: sin as f32,
        }
    }

    // The first stage has a unit twiddle, so it needs no trigonometry.
    fn radix_two_stage(samples: &mut [Iq32]) {
        for pair in samples.as_chunks_mut::<2>().0 {
            let (even, odd) = (pair[0], pair[1]);
            pair[0] = even + odd;
            pair[1] = Self::difference(even, odd);
        }
    }

    fn radix_four_block(&self, block: &mut [Iq32]) {
        let quarter = block.len() / 4;
        let sign = if self.inverse { 1.0 } else { -1.0 };
        let stride = self.len / block.len();
        for i0 in 0..quarter {
            let (i1, i2, i3) = (i0 + quarter, i0 + 2 * quarter, i0 + 3 * quarter);
            let power = stride * i0;
            // Bit reversal leaves the quarters in residue order 0, 2, 1, 3.
            let a = block[i0];
            let b = block[i2] * self.twiddles[power];
            let c = block[i1] * self.twiddles[2 * power];
            let d = block[i3] * self.twiddles[3 * power];
            let (even_sum, even_diff) = (a + c, Self::difference(a, c));
            let (odd_sum, odd_diff) = (b + d, Self::difference(b, d));
            let rotated = Iq32 {
                re: -(sign as f32) * odd_diff.im,
                im: sign as f32 * odd_diff.re,
            };
            block[i0] = even_sum + odd_sum;
            block[i1] = even_diff + rotated;
            block[i2] = Self::difference(even_sum, odd_sum);
            block[i3] = Self::difference(even_diff, rotated);
        }
    }

    fn butterflies(&self, samples: &mut [Iq32]) {
        // An odd stage count needs one radix-two pass before the radix-four stages.
        let mut width = 4;
        if self.len.trailing_zeros() % 2 == 1 {
            Self::radix_two_stage(samples);
            width = 8;
        }
        while width <= self.len {
            for block in samples.chunks_exact_mut(width) {
                self.radix_four_block(block);
            }
            width *= 4;
        }
    }

    fn transform(&self, samples: &mut [Iq32]) {
        self.rearrange(samples);
        self.butterflies(samples);
        self.normalize(samples);
    }

    fn normalize(&self, samples: &mut [Iq32]) {
        if !self.inverse {
            return;
        }
        let scale = 1.0 / self.len as f32;
        for sample in samples {
            sample.re *= scale;
            sample.im *= scale;
        }
    }
}

impl DspBlock for Fft {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        if input.len() != self.len {
            return Err(PhyError::InvalidParameter("length"));
        }
        if output.len() < self.len {
            return Err(PhyError::BufferTooSmall {
                required: self.len,
                provided: output.len(),
            });
        }
        output[..self.len].copy_from_slice(input);
        self.transform(&mut output[..self.len]);
        Ok(self.len)
    }

    fn reset(&mut self) {}
}

/// A fixed-length forward spectrum of real samples with reusable FFT scratch space.
pub struct RealSpectrum {
    fft: Fft,
    scratch: Vec<Iq32>,
}

impl RealSpectrum {
    /// Builds a spectrum for a positive power-of-two input length.
    /// Returns an invalid length error if the scratch buffer exceeds the byte limit.
    pub fn new(len: usize) -> Result<Self, PhyError> {
        let fft = Fft::new(len)?;
        if len > isize::MAX as usize / core::mem::size_of::<Iq32>() {
            return Err(PhyError::InvalidParameter("length"));
        }
        Ok(Self {
            fft,
            scratch: vec![Iq32::default(); len],
        })
    }
}

impl DspBlock for RealSpectrum {
    type In = f32;
    type Out = Iq32;

    /// Writes `len / 2 + 1` unscaled bins in frequency order, starting at DC.
    /// For lengths above one, the final bin is the separate Nyquist bin.
    fn process(&mut self, input: &[f32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        if input.len() != self.fft.len {
            return Err(PhyError::InvalidParameter("length"));
        }
        let bins = self.fft.len / 2 + 1;
        if output.len() < bins {
            return Err(PhyError::BufferTooSmall {
                required: bins,
                provided: output.len(),
            });
        }
        for (sample, &re) in self.scratch.iter_mut().zip(input) {
            *sample = Iq32 { re, im: 0.0 };
        }
        self.fft.transform(&mut self.scratch);
        output[..bins].copy_from_slice(&self.scratch[..bins]);
        Ok(bins)
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_stores_three_quarters_of_a_turn() {
        for (len, count) in [(1, 0), (2, 0), (4, 3), (8, 6), (1024, 768)] {
            for plan in [Fft::new(len), Fft::inverse(len)] {
                assert_eq!(plan.unwrap().twiddles.len(), count);
            }
        }
    }
}
