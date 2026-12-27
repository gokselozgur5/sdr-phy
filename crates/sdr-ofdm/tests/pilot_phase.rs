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
    let data = [ONE, J];
    assert_eq!(tracker.update(&[zero], &[ONE]), support);
    assert_eq!(tracker.update(&[ONE, ONE], &[ONE, minus]), support);
    assert_eq!(
        tracker.update(&[ONE], &[]),
        Err(PhyError::InvalidParameter("pilot count"))
    );
    assert_eq!(tracker.phase(), FRAC_PI_2);
    assert_eq!(data, [ONE, J]);
}
