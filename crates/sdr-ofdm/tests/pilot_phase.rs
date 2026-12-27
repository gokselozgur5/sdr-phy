use sdr_dsp::{Iq32, PhyError};
use sdr_ofdm::PhaseTracker;
use std::f32::consts::FRAC_PI_2;

const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };
const J: Iq32 = Iq32 { re: 0.0, im: 1.0 };

#[test]
fn estimate_has_the_sign_of_the_received_rotation() {
    let mut tracker = PhaseTracker::default();
    assert_eq!(tracker.update(&[ONE], &[J]), Ok(FRAC_PI_2));
    assert_eq!(tracker.phase(), FRAC_PI_2);
}

#[test]
fn unusable_pilot_is_omitted() {
    let nan = Iq32 {
        re: f32::NAN,
        im: 0.0,
    };
    let mut tracker = PhaseTracker::default();
    assert_eq!(tracker.update(&[ONE, ONE], &[J, nan]), Ok(FRAC_PI_2));
    assert_eq!(tracker.update(&[ONE, nan], &[J, ONE]), Ok(FRAC_PI_2));
}

#[test]
fn insufficient_support_keeps_phase_and_data() {
    let zero = Iq32 { re: 0.0, im: 0.0 };
    let minus = Iq32 { re: -1.0, im: 0.0 };
    let support = Err(PhyError::InvalidParameter("pilot support"));
    let mut tracker = PhaseTracker::default();
    tracker.update(&[ONE], &[J]).unwrap();
    let mut data = [ONE, J];
    assert_eq!(tracker.correct(&[zero], &[ONE], &mut data), support);
    let cancelled = tracker.correct(&[ONE, ONE], &[ONE, minus], &mut data);
    assert_eq!(cancelled, support);
    assert_eq!(
        tracker.correct(&[ONE], &[], &mut data),
        Err(PhyError::InvalidParameter("pilot count"))
    );
    assert_eq!(tracker.phase(), FRAC_PI_2);
    assert_eq!(data, [ONE, J]);
}

#[test]
fn derotation_recovers_a_phase_sequence() {
    let sent = [ONE, J, Iq32 { re: -0.6, im: -0.8 }];
    let mut tracker = PhaseTracker::default();
    for angle in [0.1_f32, 0.2, 0.3] {
        let (sin, cos) = angle.sin_cos();
        let mut symbol = sent.map(|v| v * Iq32 { re: cos, im: sin });
        let pilots = symbol;
        let estimate = tracker.correct(&sent, &pilots, &mut symbol).unwrap();
        assert!((estimate - angle).abs() < 1e-5);
        for (got, want) in symbol.iter().zip(&sent) {
            assert!((got.re - want.re).abs() < 1e-5 && (got.im - want.im).abs() < 1e-5);
        }
    }
}
