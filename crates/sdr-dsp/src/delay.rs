use crate::PhyError;

/// Returns the group delay in samples for a finite, nonempty tap vector.
///
/// The delay is `(tap_count - 1) / 2`, an integer for an odd length and a
/// half-sample for an even length.
pub fn fir_group_delay(taps: &[f32]) -> Result<Option<f32>, PhyError> {
    if taps.is_empty() || taps.iter().any(|tap| !tap.is_finite()) {
        return Err(PhyError::InvalidParameter("taps"));
    }
    Ok(Some((taps.len() - 1) as f32 * 0.5))
}
