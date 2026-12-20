use crate::PhyError;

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
}
