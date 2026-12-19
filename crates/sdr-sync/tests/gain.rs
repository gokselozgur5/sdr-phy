use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::gain::RmsGain;

#[test]
fn amplitude_step_matches_exponential_power_response() {
    let mut gain = RmsGain::new(1.0, [0.1, 10.0], 0.125).unwrap();
    let mut previous_power = 0.0;
    for amplitude in [0.5, 2.0] {
        let sample = Iq32 {
            re: 0.0,
            im: amplitude,
        };
        let mut output = [Iq32::default(); 64];
        assert_eq!(gain.process(&[sample; 64], &mut output).unwrap(), 64);
        let power = f64::from(amplitude).powi(2);
        for (index, adjusted) in output.iter().enumerate() {
            let decay = 0.875_f64.powi(index as i32 + 1);
            let expected_power = power + (previous_power - power) * decay;
            let expected = f64::from(amplitude) / expected_power.sqrt();
            assert!((f64::from(adjusted.im) - expected).abs() < 1e-6);
            assert_eq!(adjusted.re, 0.0);
        }
        previous_power = power + (previous_power - power) * 0.875_f64.powi(64);
    }
}

#[test]
fn silence_uses_bounded_gain_and_recovers() {
    let mut gain = RmsGain::new(1.0, [0.25, 4.0], 0.25).unwrap();
    let silence = [Iq32::default(); 64];
    let mut output = silence;
    assert_eq!(gain.process(&silence, &mut output).unwrap(), 64);
    assert_eq!(output, silence);

    let quiet = Iq32 { re: 0.125, im: 0.0 };
    gain.process(&[quiet], &mut output).unwrap();
    assert_eq!(output[0].re, 0.5);

    let signal = Iq32 { re: 2.0, im: 0.0 };
    gain.process(&[signal; 64], &mut output).unwrap();
    assert!(output.iter().all(|sample| sample.re.is_finite()));
    assert!((output[63].re - 1.0).abs() < 1e-6);
}
