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

#[test]
fn short_output_preserves_stream_position_and_destination() {
    use sdr_dsp::PhyError;

    let mut gain = RmsGain::new(1.0, [0.01, 10.0], 0.25).unwrap();
    let mut reference = RmsGain::new(1.0, [0.01, 10.0], 0.25).unwrap();
    let prefix = Iq32 { re: 0.5, im: 0.0 };
    let input = [Iq32 { re: 2.0, im: 1.0 }; 2];
    let mut short = [prefix];
    let mut actual = [prefix; 3];
    let mut expected = [prefix; 2];

    assert_eq!(gain.apply(prefix), reference.apply(prefix));
    assert_eq!(
        gain.process(&input, &mut short),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(short, [prefix]);
    assert_eq!(gain.process(&[], &mut actual).unwrap(), 0);
    assert_eq!(actual, [prefix; 3]);
    assert_eq!(gain.process(&input, &mut actual).unwrap(), 2);
    reference.process(&input, &mut expected).unwrap();
    assert_eq!(actual[..2], expected);
    assert_eq!(actual[2], prefix);

    gain.reset();
    let mut fresh = RmsGain::new(1.0, [0.01, 10.0], 0.25).unwrap();
    assert_eq!(gain.apply(prefix), fresh.apply(prefix));
}

#[test]
fn invalid_configuration_returns_typed_errors() {
    use sdr_dsp::PhyError;

    for (target, limits, smoothing, parameter) in [
        (f32::NAN, [0.25, 4.0], 0.5, "target_rms"),
        (0.0, [0.25, 4.0], 0.5, "target_rms"),
        (1.0, [0.0, 4.0], 0.5, "gain_limits"),
        (1.0, [4.0, 0.25], 0.5, "gain_limits"),
        (1.0, [0.25, f32::INFINITY], 0.5, "gain_limits"),
        (1.0, [0.25, 4.0], f32::NAN, "smoothing"),
        (1.0, [0.25, 4.0], 0.0, "smoothing"),
        (1.0, [0.25, 4.0], 1.01, "smoothing"),
    ] {
        assert_eq!(
            RmsGain::new(target, limits, smoothing).err(),
            Some(PhyError::InvalidParameter(parameter))
        );
    }
}

#[test]
fn extreme_and_nonfinite_inputs_do_not_corrupt_power() {
    let mut gain = RmsGain::new(1.0, [f32::from_bits(1), 4.0], 1.0).unwrap();
    let extreme = Iq32 {
        re: f32::MAX,
        im: f32::MAX,
    };
    let adjusted = gain.apply(extreme);
    assert!((adjusted.re - core::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    assert_eq!(adjusted.im, adjusted.re);

    let invalid = Iq32 {
        re: f32::INFINITY,
        im: 0.0,
    };
    assert_eq!(gain.apply(invalid), invalid);
    let signal = Iq32 { re: 2.0, im: 0.0 };
    assert_eq!(gain.apply(signal), Iq32 { re: 1.0, im: 0.0 });
}

#[test]
fn finite_output_saturates_with_component_sign() {
    for (sample, expected) in [
        (
            Iq32 { re: 1e36, im: 0.0 },
            Iq32 {
                re: f32::MAX,
                im: 0.0,
            },
        ),
        (
            Iq32 { re: 0.0, im: -1e36 },
            Iq32 {
                re: 0.0,
                im: -f32::MAX,
            },
        ),
    ] {
        let mut gain = RmsGain::new(1e38, [1.0, 1000.0], 0.01).unwrap();
        let mut output = [Iq32::default()];
        assert_eq!(gain.process(&[sample], &mut output).unwrap(), 1);
        assert_eq!(output, [expected]);
    }
}
