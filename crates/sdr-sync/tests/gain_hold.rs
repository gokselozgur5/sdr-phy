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
