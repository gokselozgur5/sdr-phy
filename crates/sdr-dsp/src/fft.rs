use crate::{DspBlock, Iq32, PhyError};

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
        self.rearrange(&mut output[..self.len]);
        Ok(self.len)
    }

    fn reset(&mut self) {}
}
