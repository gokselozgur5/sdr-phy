use sdr_dsp::PhyError;

const MIN_SPREADING_FACTOR: u8 = 7;
const MAX_SPREADING_FACTOR: u8 = 12;

/// Offline cyclic chirp generator sampled at the chip rate.
///
/// Spreading factors 7 through 12 emit `2^SF` chips per symbol. The sample
/// rate equals the configured bandwidth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chirp {
    chips: usize,
}

impl Chirp {
    /// Builds a generator for a supported spreading factor and bandwidth.
    ///
    /// `bandwidth` is in hertz and must be finite and positive.
    pub fn new(spreading_factor: u8, bandwidth: f64) -> Result<Self, PhyError> {
        if !(MIN_SPREADING_FACTOR..=MAX_SPREADING_FACTOR).contains(&spreading_factor) {
            return Err(PhyError::InvalidParameter("spreading factor"));
        }
        if !bandwidth.is_finite() || bandwidth <= 0.0 {
            return Err(PhyError::InvalidParameter("bandwidth"));
        }
        Ok(Self {
            chips: 1 << spreading_factor,
        })
    }

    /// Returns the number of chips written for each symbol.
    pub fn chips_per_symbol(&self) -> usize {
        self.chips
    }
}
