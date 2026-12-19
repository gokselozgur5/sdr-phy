use sdr_dsp::PhyError;

pub(crate) fn check_capacity(required: usize, provided: usize) -> Result<(), PhyError> {
    if provided < required {
        return Err(PhyError::BufferTooSmall { required, provided });
    }
    Ok(())
}
