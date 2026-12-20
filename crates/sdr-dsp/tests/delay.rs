use sdr_dsp::fir_group_delay;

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
