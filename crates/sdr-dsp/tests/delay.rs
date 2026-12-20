use sdr_dsp::{fir_group_delay, PhyError};

#[test]
fn odd_and_even_symmetric_kernels_report_integer_or_half_sample_delay() {
    assert_eq!(fir_group_delay(&[1.0]), Ok(Some(0.0)));
    assert_eq!(fir_group_delay(&[0.25, 0.5, 0.25]), Ok(Some(1.0)));
    assert_eq!(fir_group_delay(&[0.5, 0.5]), Ok(Some(0.5)));
    assert_eq!(fir_group_delay(&[0.1, 0.4, 0.4, 0.1]), Ok(Some(1.5)));
    assert_eq!(
        fir_group_delay(&[0.0625, 0.25, 0.375, 0.25, 0.0625]),
        Ok(Some(2.0))
    );
}

#[test]
fn asymmetric_kernel_does_not_claim_a_constant_delay() {
    assert_eq!(fir_group_delay(&[1.0, 2.0, -1.0]), Ok(None));
    assert_eq!(fir_group_delay(&[0.1, 0.2, 0.3, 0.4]), Ok(None));
    assert_eq!(
        fir_group_delay(&[]),
        Err(PhyError::InvalidParameter("taps"))
    );
    assert_eq!(
        fir_group_delay(&[1.0, f32::NAN, 1.0]),
        Err(PhyError::InvalidParameter("taps"))
    );
}
