use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::gain::RmsGain;

#[test]
fn steady_level_survives_a_muted_interval() {
    let mut gain = RmsGain::new(1.0, [0.25, 8.0], 0.5).unwrap();
    let signal = Iq32 { re: 0.5, im: 0.0 };
    let silence = Iq32 { re: 0.0, im: 0.0 };
    let mut output = [silence; 64];
    gain.process(&[signal; 64], &mut output).unwrap();
    let steady = output[63];
    assert_eq!(steady.re, 1.0);

    gain.set_hold(true);
    gain.process(&[silence; 64], &mut output).unwrap();
    assert!(output
        .iter()
        .all(|sample| sample.re == 0.0 && sample.im == 0.0));

    gain.set_hold(false);
    gain.process(&[signal; 64], &mut output).unwrap();
    assert!(output.iter().all(|sample| sample.re == steady.re));
}

#[test]
fn first_unmuted_sample_uses_held_gain_and_reset_clears_hold() {
    let mut gain = RmsGain::new(1.0, [0.25, 8.0], 1.0).unwrap();
    let signal = Iq32 { re: 0.5, im: 0.0 };
    let louder = Iq32 { re: 1.0, im: 0.0 };
    assert_eq!(gain.apply(signal).re, 1.0);
    gain.set_hold(true);
    gain.apply(Iq32 { re: 0.0, im: 0.0 });
    gain.set_hold(false);
    assert_eq!(gain.apply(louder).re, 2.0);
    assert_eq!(gain.apply(louder).re, 1.0);

    gain.set_hold(true);
    gain.reset();
    assert_eq!(gain.apply(signal).re, 1.0);
}

#[test]
fn release_without_an_estimate_tracks_the_first_signal_sample() {
    let silence = Iq32 { re: 0.0, im: 0.0 };
    let signal = Iq32 { re: 4.0, im: 0.0 };
    let mut tracking = RmsGain::new(1.0, [0.25, 8.0], 0.5).unwrap();
    tracking.apply(silence);
    let expected = tracking.apply(signal).re;

    let mut held = RmsGain::new(1.0, [0.25, 8.0], 0.5).unwrap();
    held.set_hold(true);
    held.apply(silence);
    held.set_hold(false);
    assert_eq!(held.apply(signal).re, expected);

    held.reset();
    held.set_hold(true);
    held.set_hold(false);
    held.apply(silence);
    assert_eq!(held.apply(signal).re, expected);
}

#[test]
fn hold_before_any_power_is_ignored() {
    let sample = |re| Iq32 { re, im: 0.0 };
    let mut gain = RmsGain::new(1.0, [0.25, 8.0], 1.0).unwrap();
    gain.set_hold(true);
    assert!(!gain.is_held());
    assert_eq!(gain.apply(sample(0.5)).re, 1.0);
    assert_eq!(gain.apply(sample(1.0)).re, 1.0);
    gain.set_hold(true);
    assert!(gain.is_held());
    assert_eq!(gain.apply(sample(0.25)).re, 0.25);
}

#[test]
fn hold_after_reset_or_only_silence_is_ignored() {
    let silence = Iq32 { re: 0.0, im: 0.0 };
    let signal = Iq32 { re: 0.5, im: 0.0 };
    let mut gain = RmsGain::new(1.0, [0.25, 8.0], 1.0).unwrap();
    gain.apply(signal);
    gain.reset();
    gain.set_hold(true);
    assert!(!gain.is_held());

    gain.apply(silence);
    gain.set_hold(true);
    assert!(!gain.is_held());
    assert_eq!(gain.apply(signal).re, 1.0);
}

#[test]
fn nonfinite_sample_passes_through_without_changing_state() {
    let signal = Iq32 { re: 0.5, im: 0.0 };
    let invalid = Iq32 {
        re: f32::INFINITY,
        im: 0.0,
    };
    let mut gain = RmsGain::new(1.0, [0.25, 8.0], 1.0).unwrap();
    assert_eq!(gain.apply(invalid).re, f32::INFINITY);
    gain.set_hold(true);
    assert!(!gain.is_held());

    gain.apply(signal);
    gain.set_hold(true);
    gain.set_hold(false);
    assert_eq!(gain.apply(invalid).re, f32::INFINITY);
    assert_eq!(gain.apply(Iq32 { re: 1.0, im: 0.0 }).re, 2.0);
}

#[test]
fn hold_is_ignored_only_while_the_required_gain_exceeds_the_maximum() {
    let sample = |re| Iq32 { re, im: 0.0 };
    let mut gain = RmsGain::new(1.0, [0.25, 8.0], 1.0).unwrap();
    gain.apply(sample(1e-6));
    gain.set_hold(true);
    assert!(!gain.is_held());
    assert_eq!(gain.apply(sample(0.5)).re, 1.0);

    gain.apply(sample(0.125));
    gain.set_hold(true);
    assert!(gain.is_held());
}
