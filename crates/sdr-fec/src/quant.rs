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
