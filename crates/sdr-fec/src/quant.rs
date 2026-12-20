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
    let scaled = (-SOFT_BIT_SCALE * llr)
        .round()
        .clamp(-SOFT_BIT_LIMIT, SOFT_BIT_LIMIT);
    Ok(scaled as i8)
}
