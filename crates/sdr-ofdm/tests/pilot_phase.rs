use sdr_dsp::Iq32;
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
