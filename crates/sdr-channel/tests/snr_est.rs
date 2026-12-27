use sdr_channel::snr_est::{measure_sample_snr, SnrRatio};
use sdr_dsp::{Iq32, PhyError};

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

#[test]
fn interval_separates_signal_and_residual_power() {
    let reference = [iq(9.0, 9.0), iq(1.0, 0.0), iq(0.0, 1.0), iq(8.0, -8.0)];
    let observed = [iq(-7.0, 3.0), iq(1.0, 1.0), iq(0.0, 0.0), iq(4.0, 4.0)];
    let measured = measure_sample_snr(&reference, &observed, 1, 2).unwrap();
    assert_eq!(measured.signal_power, 1.0);
    assert_eq!(measured.residual_power, 1.0);
    assert_eq!(measured.ratio, SnrRatio::Finite(1.0));
}

#[test]
fn zero_noise_and_absent_reference_are_explicit() {
    let reference = [iq(0.5, -0.25), iq(-1.0, 0.75)];
    let clean = measure_sample_snr(&reference, &reference, 0, 2).unwrap();
    assert_eq!(clean.residual_power, 0.0);
    assert!(clean.signal_power > 0.0);
    assert_eq!(clean.ratio, SnrRatio::Infinite);

    let absent = [Iq32::default(); 2];
    let noisy = [iq(0.0, 1.0), iq(1.0, 0.0)];
    let missing = measure_sample_snr(&absent, &noisy, 0, 2).unwrap();
    assert_eq!(missing.signal_power, 0.0);
    assert_eq!(missing.residual_power, 1.0);
    assert_eq!(missing.ratio, SnrRatio::AbsentReference);
}

#[test]
fn rejects_empty_and_out_of_range_windows() {
    let samples = [iq(1.0, 0.0), iq(0.0, 1.0)];
    for (start, len) in [(0, 0), (1, 2), (usize::MAX, 1)] {
        assert_eq!(
            measure_sample_snr(&samples, &samples, start, len),
            Err(PhyError::InvalidParameter("interval"))
        );
    }
}

#[test]
fn rejects_unequal_lengths() {
    let samples = [iq(1.0, 0.0), iq(0.0, 1.0)];
    assert_eq!(
        measure_sample_snr(&samples, &samples[..1], 0, 1),
        Err(PhyError::InvalidParameter("alignment"))
    );
}

#[test]
fn gain_offset_counts_as_noise() {
    let reference = [iq(1.0, 0.0), iq(0.0, 1.0)];
    let scaled = [iq(0.5, 0.0), iq(0.0, 0.5)];
    let measured = measure_sample_snr(&reference, &scaled, 0, 2).unwrap();
    assert_eq!(measured.ratio, SnrRatio::Finite(4.0));
}
