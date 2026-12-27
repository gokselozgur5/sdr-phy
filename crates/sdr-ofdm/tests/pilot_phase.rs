use sdr_dsp::{Iq32, PhyError};
use sdr_ofdm::PhaseTracker;
use std::f32::consts::{FRAC_PI_2, TAU};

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

#[test]
fn rounded_cancellation_is_insufficient_support() {
    let pilot = Iq32 { re: 0.1, im: 0.7 };
    let im = 0.75_f32.sqrt();
    let received = [ONE, Iq32 { re: -0.5, im }, Iq32 { re: -0.5, im: -im }].map(|r| pilot * r);
    let mut tracker = PhaseTracker::default();
    tracker.update(&[ONE], &[J]).unwrap();
    assert_eq!(
        tracker.update(&[pilot; 3], &received),
        Err(PhyError::InvalidParameter("pilot support"))
    );
    assert_eq!(tracker.phase(), FRAC_PI_2);
    // The limit is relative, so a tiny but uncancelled pilot still counts.
    let tiny = 1e-45_f32;
    let sent = [Iq32 { re: tiny, im: 0.0 }];
    let turned = [Iq32 { re: 0.0, im: tiny }];
    assert_eq!(tracker.update(&sent, &turned), Ok(FRAC_PI_2));
}

fn pilot_at(angle: f32) -> [Iq32; 1] {
    let (im, re) = angle.sin_cos();
    [Iq32 { re, im }]
}

#[test]
fn phase_is_unwrapped() {
    let mut tracker = PhaseTracker::default();
    for sign in [1.0_f32, -1.0] {
        for angle in [3.0, 3.2, 3.4].map(|a| sign * a) {
            let mut data = pilot_at(angle);
            let got = tracker.correct(&[ONE], &pilot_at(angle), &mut data);
            assert!((got.unwrap() - angle).abs() < 1e-3, "{angle}: {got:?}");
            assert!((data[0].re - 1.0).abs() < 1e-5 && data[0].im.abs() < 1e-5);
        }
        tracker.reset();
        assert_eq!(tracker.phase(), 0.0);
    }
    let got = tracker.update(&[ONE], &pilot_at(3.4)).unwrap();
    assert!((got - (3.4 - TAU)).abs() < 1e-3, "after reset: {got}");
}
