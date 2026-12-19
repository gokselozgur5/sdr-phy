use sdr_dsp::{DspBlock, Iq32, NcoMixer, PhyError};

const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };
const I: Iq32 = Iq32 { re: 0.0, im: 1.0 };

#[test]
fn quarter_turn_mixes_with_positive_rotation() {
    let mut output = [Iq32::default(); 4];
    let mut mixer = NcoMixer::new(8.0, 2.0).unwrap();
    assert_eq!(mixer.process(&[ONE; 4], &mut output), Ok(4));
    for (actual, expected) in output.into_iter().zip([
        ONE,
        I,
        Iq32 { re: -1.0, im: 0.0 },
        Iq32 { re: 0.0, im: -1.0 },
    ]) {
        assert!((actual.re - expected.re).abs() <= 2e-6, "{actual:?}");
        assert!((actual.im - expected.im).abs() <= 2e-6, "{actual:?}");
    }
}

fn sample(mixer: &mut NcoMixer) -> Iq32 {
    let mut output = [Iq32::default()];
    assert_eq!(mixer.process(&[ONE], &mut output), Ok(1));
    output[0]
}

fn compare_partitions(whole: &mut NcoMixer, split: &mut NcoMixer) {
    let input = [Iq32 { re: 0.75, im: -0.5 }; 17];
    let mut expected = [Iq32::default(); 17];
    let mut actual = expected;
    assert_eq!(whole.process(&input, &mut expected), Ok(17));
    let mut start = 0;
    for count in [1, 0, 3, 5, 8] {
        let end = start + count;
        assert_eq!(
            split.process(&input[start..end], &mut actual[start..end]),
            Ok(count)
        );
        start = end;
    }
    assert_eq!(actual, expected);
    assert_eq!(sample(split), sample(whole));
}

#[test]
fn phase_is_independent_of_partition() {
    for frequency in [1.3, -1.3] {
        let mut whole = NcoMixer::new(8.0, frequency).unwrap();
        let mut split = NcoMixer::new(8.0, frequency).unwrap();
        compare_partitions(&mut whole, &mut split);
    }
}

#[test]
fn retune_preserves_phase_and_reset_keeps_new_frequency() {
    let mut whole = NcoMixer::new(8.0, 2.0).unwrap();
    let mut split = NcoMixer::new(8.0, 2.0).unwrap();
    let mut reference = NcoMixer::new(8.0, 2.0).unwrap();
    for mixer in [&mut whole, &mut split, &mut reference] {
        assert_eq!(sample(mixer), ONE);
    }
    let saved_phase = sample(&mut reference);
    for mixer in [&mut whole, &mut split] {
        mixer.set_frequency(-2.0).unwrap();
        assert_eq!(sample(mixer), saved_phase);
        assert_eq!(sample(mixer), ONE);
    }
    compare_partitions(&mut whole, &mut split);

    whole.reset();
    split.reset();
    assert_eq!(sample(&mut whole), ONE);
    assert_eq!(sample(&mut split), ONE);
    let negative_i = Iq32 { re: 0.0, im: -1.0 };
    for mixer in [&mut whole, &mut split] {
        let actual = sample(mixer);
        assert!(actual.re.abs() <= 2e-6);
        assert!((actual.im - negative_i.im).abs() <= 2e-6);
    }
    compare_partitions(&mut whole, &mut split);
}

#[test]
fn short_buffer_preserves_output_and_phase() {
    let mut mixer = NcoMixer::new(8.0, 2.0).unwrap();
    let mut reference = NcoMixer::new(8.0, 2.0).unwrap();
    assert_eq!(sample(&mut mixer), sample(&mut reference));
    let mut output = [ONE];
    assert_eq!(
        mixer.process(&[ONE; 2], &mut output),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1
        })
    );
    assert_eq!(output, [ONE]);
    assert_eq!(sample(&mut mixer), sample(&mut reference));
}

#[test]
fn rejects_invalid_parameters_without_changing_the_tuning() {
    for rate in [0.0, -1.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert_eq!(
            NcoMixer::new(rate, 1.0).err(),
            Some(PhyError::InvalidParameter("sample_rate"))
        );
    }
    let mut mixer = NcoMixer::new(8.0, 2.0).unwrap();
    let mut reference = NcoMixer::new(8.0, 2.0).unwrap();
    assert_eq!(sample(&mut mixer), sample(&mut reference));
    for frequency in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let error = PhyError::InvalidParameter("frequency");
        assert_eq!(NcoMixer::new(8.0, frequency).err(), Some(error));
        assert_eq!(mixer.set_frequency(frequency), Err(error));
        assert_eq!(sample(&mut mixer), sample(&mut reference));
    }
}

#[test]
fn reduces_extreme_finite_frequencies_before_division() {
    let mut mixer = NcoMixer::new(f64::MIN_POSITIVE, f64::MAX).unwrap();
    assert_eq!(sample(&mut mixer), ONE);
    assert_eq!(sample(&mut mixer), ONE);
    mixer.set_frequency(-f64::MAX).unwrap();
    assert_eq!(sample(&mut mixer), ONE);
    assert_eq!(sample(&mut mixer), ONE);
}
