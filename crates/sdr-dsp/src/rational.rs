use crate::{Decimator, Interpolator, PhyError};

/// A causal rational-rate converter: interpolation followed by decimation.
///
/// Both FIR stages keep their history and phase between calls.
pub struct RationalResampler {
    up: Interpolator,
    down: Decimator,
}

impl RationalResampler {
    /// Copies both sets of unscaled taps, zero-delay coefficient first.
    ///
    /// The output rate is `interpolation / decimation` times the input rate.
    /// The ratio is used as given and is not reduced.
    pub fn new(
        interpolation_taps: &[f32],
        interpolation: usize,
        decimation_taps: &[f32],
        decimation: usize,
    ) -> Result<Self, PhyError> {
        let up = Interpolator::new(interpolation_taps, interpolation)?;
        let down = Decimator::new(decimation_taps, decimation)?;
        Ok(Self { up, down })
    }

    /// Returns the exact output count for the next chunk at the current stream phase.
    ///
    /// Returns an error if the interpolated count cannot be represented as a `usize`.
    pub fn output_len(&self, input_len: usize) -> Result<usize, PhyError> {
        Ok(self.down.output_len(self.up.output_len(input_len)?))
    }
}
