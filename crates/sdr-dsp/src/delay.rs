use crate::PhyError;

/// Returns the constant group delay of a symmetric FIR kernel, in samples.
///
/// Odd lengths yield an integer. Even lengths yield a half-sample.
/// An asymmetric kernel returns `Ok(None)` rather than a constant delay.
pub fn fir_group_delay(taps: &[f32]) -> Result<Option<f32>, PhyError> {
    if taps.is_empty() || taps.iter().any(|tap| !tap.is_finite()) {
        return Err(PhyError::InvalidParameter("taps"));
    }
    if taps.iter().ne(taps.iter().rev()) {
        return Ok(None);
    }
    Ok(Some((taps.len() - 1) as f32 * 0.5))
}
