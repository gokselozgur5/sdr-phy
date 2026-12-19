use sdr_dsp::Iq32;
use sdr_sync::mueller::{MuellerMullerDetector, MuellerMullerTiming};

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

#[test]
fn signed_real_and_complex_detector_traces() {
    let mut detector = MuellerMullerDetector::default();
    for (sample, decision, expected) in [
        (iq(1.0, 0.0), iq(1.0, 0.0), 0.0),
        (iq(-0.75, 0.0), iq(-1.0, 0.0), 0.25),
        (iq(1.5, 0.0), iq(1.0, 0.0), -0.75),
        (iq(-1.25, 0.0), iq(-1.0, 0.0), 0.25),
    ] {
        assert_eq!(detector.push(sample, decision), expected);
    }

    detector.reset();
    for (sample, decision, expected) in [
        (iq(1.0, 0.5), iq(1.0, 1.0), 0.0),
        (iq(-0.75, -0.25), iq(-1.0, -1.0), 0.5),
        (iq(1.5, 0.75), iq(1.0, 1.0), -1.25),
    ] {
        assert_eq!(detector.push(sample, decision), expected);
    }
}

#[test]
fn schedules_across_both_boundaries_and_resets() {
    let mut timing = MuellerMullerTiming::new(0.125, 0.125)
        .unwrap()
        .with_initial_fraction(0.875)
        .unwrap();
    for (sample, decision, advance, phase) in [
        (1.0, 1.0, 1, 0.875),
        (0.0, -1.0, 2, 0.125),
        (2.0, 1.0, 0, 0.875),
    ] {
        assert_eq!(timing.push(iq(sample, 0.0), iq(decision, 0.0)), advance);
        assert_eq!(timing.fractional_phase(), phase);
    }

    timing.reset();
    assert_eq!(timing.push(iq(-1.0, 0.0), iq(-1.0, 0.0)), 1);
    assert_eq!(timing.fractional_phase(), 0.875);
}

#[test]
fn split_batch_and_short_buffer_retry_match_contiguous_processing() {
    let input = [
        (iq(1.0, 0.5), iq(1.0, 1.0)),
        (iq(-0.75, -0.25), iq(-1.0, -1.0)),
        (iq(1.5, 0.75), iq(1.0, 1.0)),
    ];
    let mut whole = MuellerMullerTiming::new(0.125, 0.125).unwrap();
    let mut split = MuellerMullerTiming::new(0.125, 0.125).unwrap();
    let mut expected = [(0, 0.0); 3];
    let mut actual = [(usize::MAX, -1.0); 4];
    assert_eq!(whole.process(&input, &mut expected), Ok(3));
    assert_eq!(split.process(&input[..1], &mut actual[..1]), Ok(1));
    let phase = split.fractional_phase();
    assert_eq!(
        split.process(&input[1..], &mut actual[1..2]),
        Err(sdr_dsp::PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(split.fractional_phase(), phase);
    assert_eq!(actual[1], (usize::MAX, -1.0));
    assert_eq!(split.process(&input[1..], &mut actual[1..]), Ok(2));
    assert_eq!(actual[..3], expected);
    assert_eq!(actual[3], (usize::MAX, -1.0));
    assert_eq!(split.process(&[], &mut []), Ok(0));
}

#[test]
fn preserves_small_phase_and_wraps_small_negative_correction() {
    let fraction = f64::EPSILON / 4.0;
    let mut timing = MuellerMullerTiming::new(fraction, 0.0)
        .unwrap()
        .with_initial_fraction(fraction)
        .unwrap();
    assert_eq!(timing.push(iq(1.0, 0.0), iq(1.0, 0.0)), 1);
    assert_eq!(timing.fractional_phase(), fraction);

    let mut timing = timing.with_initial_fraction(0.0).unwrap();
    timing.push(iq(1.0, 0.0), iq(1.0, 0.0));
    assert_eq!(timing.push(iq(-2.0, 0.0), iq(-1.0, 0.0)), 0);
    assert_eq!(timing.fractional_phase(), 1.0 - f64::EPSILON / 2.0);
}

#[test]
fn rejects_invalid_gains_and_initial_fractions() {
    use sdr_dsp::PhyError::InvalidParameter;

    for invalid in [f64::NAN, f64::INFINITY, -0.125, 1.125] {
        assert_eq!(
            MuellerMullerTiming::new(invalid, 0.0).err(),
            Some(InvalidParameter("proportional_gain"))
        );
        assert_eq!(
            MuellerMullerTiming::new(0.0, invalid).err(),
            Some(InvalidParameter("integral_gain"))
        );
    }

    for invalid in [f64::NAN, f64::INFINITY, -0.125, 1.0] {
        let timing = MuellerMullerTiming::new(0.0, 1.0).unwrap();
        assert_eq!(
            timing.with_initial_fraction(invalid).err(),
            Some(InvalidParameter("initial_fraction"))
        );
    }
}

#[test]
fn invalid_observations_discard_detector_history() {
    let mut detector = MuellerMullerDetector::default();
    let positive = iq(1.0, 0.0);
    let negative = iq(-1.0, 0.0);
    let invalid = iq(0.0, f32::NAN);
    for (sample, decision) in [(invalid, positive), (positive, invalid)] {
        detector.reset();
        detector.push(positive, positive);
        assert_eq!(detector.push(sample, decision), 0.0);
        assert_eq!(detector.push(iq(-2.0, 0.0), negative), 0.0);
        assert_eq!(detector.push(positive, positive), 1.0);
    }
}

#[test]
fn integral_correction_is_bounded_and_persists_without_detector_error() {
    let mut timing = MuellerMullerTiming::new(0.0, 1.0).unwrap();
    let decision = iq(1.0, 0.0);
    timing.push(decision, decision);
    timing.push(iq(8.0, 0.0), decision);
    assert_eq!(timing.fractional_phase(), 0.25);
    timing.push(iq(8.0, 0.0), decision);
    assert_eq!(timing.fractional_phase(), 0.5);
}
