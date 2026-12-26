use crate::{Decimator, DspBlock, Interpolator, Iq32, PhyError};

/// A causal rational-rate converter: interpolation followed by decimation.
///
/// Both FIR stages keep their history and phase between calls.
pub struct RationalResampler {
    up: Interpolator,
    down: Decimator,
    /// Holds the interpolated samples of one input sample.
    upsampled: Box<[Iq32]>,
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
        let mut upsampled = Vec::new();
        upsampled
            .try_reserve_exact(interpolation)
            .map_err(|_| PhyError::InvalidParameter("factor"))?;
        upsampled.resize(interpolation, Iq32::default());
        Ok(Self {
            up,
            down,
            upsampled: upsampled.into_boxed_slice(),
        })
    }

    /// Returns the exact output count for the next chunk at the current stream phase.
    ///
    /// Returns an error if the interpolated count cannot be represented as a `usize`.
    pub fn output_len(&self, input_len: usize) -> Result<usize, PhyError> {
        Ok(self.down.output_len(self.up.output_len(input_len)?))
    }
}

impl DspBlock for RationalResampler {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        let required = self.output_len(input.len())?;
        if output.len() < required {
            return Err(PhyError::BufferTooSmall {
                required,
                provided: output.len(),
            });
        }

        let mut written = 0;
        for sample in input.chunks(1) {
            self.up.process(sample, &mut self.upsampled)?;
            written += self
                .down
                .process(&self.upsampled, &mut output[written..required])?;
        }
        Ok(written)
    }

    fn reset(&mut self) {
        self.up.reset();
        self.down.reset();
    }
}
