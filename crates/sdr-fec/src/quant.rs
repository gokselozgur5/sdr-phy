use sdr_dsp::PhyError;

/// Quantizer steps per unit likelihood.
pub const SOFT_BIT_SCALE: f32 = 4.0;

const SOFT_BIT_LIMIT: f32 = 127.0;

/// Maps one modem likelihood onto an eight-bit Viterbi sample.
///
/// Modem likelihoods are positive when zero is more likely. Viterbi samples
/// are positive when one is more likely. Zero stays zero. Finite values scale
/// by [`SOFT_BIT_SCALE`], round to nearest, and saturate at plus or minus 127.
/// Nonfinite values return an error.
pub fn quantize_likelihood(llr: f32) -> Result<i8, PhyError> {
    if !llr.is_finite() {
        return Err(PhyError::InvalidParameter("likelihood"));
    }
    Ok(quantize(llr, SOFT_BIT_SCALE))
}

fn quantize(llr: f32, scale: f32) -> i8 {
    (-scale * llr)
        .round()
        .clamp(-SOFT_BIT_LIMIT, SOFT_BIT_LIMIT) as i8
}

/// Quantizes a slice of likelihoods into caller-owned output.
///
/// Returns the number of samples written. Unused output bytes stay untouched.
/// Errors leave the output unchanged.
pub fn quantize_likelihoods(llrs: &[f32], output: &mut [i8]) -> Result<usize, PhyError> {
    quantize_batch(llrs, output, SOFT_BIT_SCALE)
}

fn quantize_batch(llrs: &[f32], output: &mut [i8], scale: f32) -> Result<usize, PhyError> {
    crate::conv::check_output_len(llrs.len(), output.len())?;
    if llrs.iter().any(|llr| !llr.is_finite()) {
        return Err(PhyError::InvalidParameter("likelihood"));
    }
    for (dst, &llr) in output.iter_mut().zip(llrs) {
        *dst = quantize(llr, scale);
    }
    Ok(llrs.len())
}

/// Quantizes modem likelihoods using a scale selected from a calibration block.
#[derive(Clone, Copy, Debug)]
pub struct SoftBitQuantizer {
    scale: f32,
}

impl Default for SoftBitQuantizer {
    fn default() -> Self {
        Self {
            scale: SOFT_BIT_SCALE,
        }
    }
}

impl SoftBitQuantizer {
    /// Updates the scale to 127 divided by the peak magnitude, capped at 127.
    ///
    /// An all-zero block keeps the active scale. Empty or nonfinite blocks
    /// return an error and leave the scale unchanged.
    pub fn calibrate(&mut self, llrs: &[f32]) -> Result<(), PhyError> {
        if llrs.is_empty() || llrs.iter().any(|llr| !llr.is_finite()) {
            return Err(PhyError::InvalidParameter("calibration block"));
        }
        let peak = llrs.iter().map(|llr| llr.abs()).fold(0.0, f32::max);
        if peak > 0.0 {
            self.scale = SOFT_BIT_LIMIT / peak.max(1.0);
        }
        Ok(())
    }

    /// Quantizes into caller-owned output using the active scale.
    ///
    /// Output and errors follow the contract of [`quantize_likelihoods`].
    pub fn quantize(&self, llrs: &[f32], output: &mut [i8]) -> Result<usize, PhyError> {
        quantize_batch(llrs, output, self.scale)
    }
}
