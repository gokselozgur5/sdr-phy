use crate::{DspBlock, Iq32, PhyError};
use core::f64::consts::TAU;

/// A fixed-length radix-two FFT or inverse FFT of `Iq32` samples.
pub struct Fft {
    len: usize,
    inverse: bool,
}

impl Fft {
    fn validate_len(len: usize) -> Result<(), PhyError> {
        if len == 0 || !len.is_power_of_two() {
            Err(PhyError::InvalidParameter("length"))
        } else {
            Ok(())
        }
    }

    /// Builds a forward transform of `len` samples.
    pub fn new(len: usize) -> Result<Self, PhyError> {
        Self::validate_len(len)?;
        Ok(Self {
            len,
            inverse: false,
        })
    }

    /// Builds an inverse transform that scales by `1 / len`.
    pub fn inverse(len: usize) -> Result<Self, PhyError> {
        Self::validate_len(len)?;
        Ok(Self { len, inverse: true })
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

    fn butterflies(&self, samples: &mut [Iq32]) {
        let mut width = 2;
        while width <= self.len {
            let half = width / 2;
            let sign = if self.inverse { 1.0 } else { -1.0 };
            let step = sign * TAU / width as f64;
            for start in (0..self.len).step_by(width) {
                for offset in 0..half {
                    let (sin, cos) = (step * offset as f64).sin_cos();
                    let twiddle = Iq32 {
                        re: cos as f32,
                        im: sin as f32,
                    };
                    let even = samples[start + offset];
                    let odd = samples[start + offset + half] * twiddle;
                    samples[start + offset] = Iq32 {
                        re: even.re + odd.re,
                        im: even.im + odd.im,
                    };
                    samples[start + offset + half] = Iq32 {
                        re: even.re - odd.re,
                        im: even.im - odd.im,
                    };
                }
            }
            width *= 2;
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
