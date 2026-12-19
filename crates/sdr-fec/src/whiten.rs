use sdr_dsp::PhyError;

/// Additive whitening with the polynomial x^8 + x^6 + x^5 + x^4 + 1.
///
/// The seed supplies the first eight sequence bits, least significant bit first.
pub struct Whitener {
    state: u8,
}

impl Whitener {
    /// Starts a sequence from a nonzero seed.
    pub fn new(seed: u8) -> Result<Self, PhyError> {
        if seed == 0 {
            return Err(PhyError::InvalidParameter("seed"));
        }
        Ok(Self { state: seed })
    }
}
