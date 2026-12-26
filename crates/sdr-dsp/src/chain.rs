//! Capacity-checked chaining of a mixer into a decimator.
//!
//! Only this two-block chain is covered: longer chains, `Interpolator`
//! and `RationalResampler` are not.

use crate::{Decimator, DspBlock, Iq32, NcoMixer, PhyError};

/// Mixes, then decimates, checking all capacity before either block runs.
pub struct MixerDecimator {
    mixer: NcoMixer,
    decimator: Decimator,
}

impl MixerDecimator {
    /// Takes both blocks at their current stream state.
    pub fn new(mixer: NcoMixer, decimator: Decimator) -> Self {
        Self { mixer, decimator }
    }

    /// Returns the exact final output count for the next chunk.
    pub fn output_len(&self, input_len: usize) -> usize {
        self.decimator.output_len(input_len)
    }

    /// Writes the decimated samples to `output` and returns their count.
    ///
    /// `scratch` holds the mixed samples and needs one slot per input sample.
    /// Short final storage is reported before short scratch.
    /// On error neither block advances and neither buffer is written.
    pub fn process(
        &mut self,
        input: &[Iq32],
        scratch: &mut [Iq32],
        output: &mut [Iq32],
    ) -> Result<usize, PhyError> {
        check(self.output_len(input.len()), output.len())?;
        check(input.len(), scratch.len())?;
        let mixed = self.mixer.process(input, scratch)?;
        self.decimator.process(&scratch[..mixed], output)
    }

    /// Resets both blocks.
    pub fn reset(&mut self) {
        self.mixer.reset();
        self.decimator.reset();
    }
}

fn check(required: usize, provided: usize) -> Result<(), PhyError> {
    if provided < required {
        return Err(PhyError::BufferTooSmall { required, provided });
    }
    Ok(())
}
