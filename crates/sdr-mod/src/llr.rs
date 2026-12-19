use sdr_dsp::{Iq32, PhyError};

pub(crate) fn check_capacity(required: usize, provided: usize) -> Result<(), PhyError> {
    if provided < required {
        return Err(PhyError::BufferTooSmall { required, provided });
    }
    Ok(())
}

pub(crate) fn validate(
    symbols: &[Iq32],
    noise_var: f32,
    provided: usize,
    width: usize,
) -> Result<usize, PhyError> {
    if !noise_var.is_finite() || noise_var <= 0.0 {
        return Err(PhyError::InvalidParameter("noise variance"));
    }
    let finite = |s: &Iq32| s.re.is_finite() && s.im.is_finite();
    if !symbols.iter().all(finite) {
        return Err(PhyError::InvalidParameter("symbols"));
    }
    let required = symbols
        .len()
        .checked_mul(width)
        .ok_or(PhyError::InvalidParameter("symbol count"))?;
    check_capacity(required, provided)?;
    Ok(required)
}
