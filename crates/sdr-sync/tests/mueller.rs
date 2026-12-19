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
