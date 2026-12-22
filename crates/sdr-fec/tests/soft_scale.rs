use sdr_dsp::PhyError;
use sdr_fec::{quantize_likelihoods, SoftBitQuantizer};

#[test]
fn calibration_reduces_clipping_and_retains_soft_decision_order() {
    let mut quantizer = SoftBitQuantizer::default();
    quantizer.calibrate(&[-63.5, -2.0, 0.0, 8.0]).unwrap();

    // Every rail hit here is clipping. No likelihood maps exactly to a rail before clamping.
    let llrs = [-80.0, -50.0, -35.0, -3.0, 0.0, 3.0, 35.0, 50.0, 80.0];
    let mut fixed = [0; 9];
    let mut adjusted = [0; 9];
    assert_eq!(quantize_likelihoods(&llrs, &mut fixed), Ok(llrs.len()));
    assert_eq!(quantizer.quantize(&llrs, &mut adjusted), Ok(llrs.len()));
    assert_eq!(fixed.iter().filter(|v| v.unsigned_abs() == 127).count(), 6);
    assert_eq!(
        adjusted.iter().filter(|v| v.unsigned_abs() == 127).count(),
        2
    );
    assert!(adjusted.windows(2).all(|pair| pair[0] > pair[1]));
    assert_eq!(adjusted, [127, 100, 70, 6, 0, -6, -70, -100, -127]);
}

#[test]
fn zero_and_invalid_blocks_preserve_the_active_scale() {
    let mut quantizer = SoftBitQuantizer::default();
    let mut soft = [0];
    quantizer.quantize(&[0.5], &mut soft).unwrap();
    assert_eq!(soft, [-2]);
    quantizer.calibrate(&[0.5]).unwrap();
    quantizer.calibrate(&[0.0, -0.0]).unwrap();
    quantizer.quantize(&[0.5], &mut soft).unwrap();
    assert_eq!(soft, [-64]);
    for invalid in [&[][..], &[500.0, f32::NAN], &[500.0, f32::INFINITY]] {
        assert_eq!(
            quantizer.calibrate(invalid),
            Err(PhyError::InvalidParameter("calibration block"))
        );
        quantizer.quantize(&[0.5], &mut soft).unwrap();
        assert_eq!(soft, [-64]);
    }
}
