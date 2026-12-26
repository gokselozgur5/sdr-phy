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

    fn radix_two_stage(&self, samples: &mut [Iq32], width: usize) {
        let half = width / 2;
        let sign = if self.inverse { 1.0 } else { -1.0 };
        let step = sign * TAU / width as f64;
        for start in (0..self.len).step_by(width) {
            for offset in 0..half {
                let twiddle = Self::twiddle(step * offset as f64);
                let even = samples[start + offset];
                let odd = samples[start + offset + half] * twiddle;
                samples[start + offset] = even + odd;
                samples[start + offset + half] = Self::difference(even, odd);
            }
        }
    }

    fn butterflies(&self, samples: &mut [Iq32]) {
        let mut width = 2;
        while width <= self.len {
            self.radix_two_stage(samples, width);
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
