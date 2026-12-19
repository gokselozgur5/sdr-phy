use sdr_dsp::{DspBlock, Interpolator, Iq32, PhyError};

#[test]
fn every_phase_matches_direct_fir_for_split_impulse() {
    let taps = [2.0, -3.0, 5.0, 7.0, -11.0, 13.0, 17.0];
    let impulse = Iq32 { re: 1.0, im: -2.0 };
    let input = [impulse, Iq32::default(), Iq32::default(), Iq32::default()];

    for factor in [1, 3, 8] {
        let mut inserted = vec![Iq32::default(); input.len() * factor];
        for (slot, sample) in inserted.iter_mut().step_by(factor).zip(input) {
            *slot = sample;
        }
        let expected: Vec<_> = (0..inserted.len())
            .map(|n| {
                let mut sum = Iq32::default();
                for (&tap, sample) in taps.iter().zip(inserted[..=n].iter().rev()) {
                    sum.re += tap * sample.re;
                    sum.im += tap * sample.im;
                }
                sum
            })
            .collect();

        let mut interpolator = Interpolator::new(&taps, factor).unwrap();
        let mut actual = vec![Iq32::default(); expected.len()];
        let (first, rest) = actual.split_at_mut(factor);
        assert_eq!(interpolator.process(&input[..1], first), Ok(factor));
        assert_eq!(interpolator.process(&input[1..], rest), Ok(3 * factor));
        assert_eq!(actual, expected, "factor {factor}");
    }
}

#[test]
fn short_output_leaves_buffer_and_stream_state_intact() {
    let zero = Iq32::default();
    let sample = Iq32 { re: 3.0, im: -4.0 };
    let sentinel = Iq32 { re: 9.0, im: 9.0 };
    let mut interpolator = Interpolator::new(&[1.0, 0.0, 0.0, 1.0], 2).unwrap();
    let mut short = [sentinel; 1];
    let mut output = [sentinel; 3];

    for (input, expected) in [(sample, [sample, zero]), (zero, [zero, sample])] {
        assert_eq!(
            interpolator.process(&[input], &mut short),
            Err(PhyError::BufferTooSmall {
                required: 2,
                provided: 1,
            })
        );
        assert_eq!(short, [sentinel]);

        assert_eq!(interpolator.process(&[input], &mut output), Ok(2));
        assert_eq!(output[..2], expected);
        assert_eq!(output[2], sentinel);
    }
}

#[test]
fn validates_configuration_and_checks_output_length_overflow() {
    assert!(matches!(
        Interpolator::new(&[1.0], 0),
        Err(PhyError::InvalidParameter("factor"))
    ));
    for taps in [&[][..], &[f32::NAN], &[f32::INFINITY]] {
        assert!(matches!(
            Interpolator::new(taps, 1),
            Err(PhyError::InvalidParameter("taps"))
        ));
    }

    let interpolator = Interpolator::new(&[1.0], usize::MAX).unwrap();
    assert_eq!(interpolator.output_len(0), Ok(0));
    assert_eq!(interpolator.output_len(1), Ok(usize::MAX));
    assert_eq!(
        interpolator.output_len(2),
        Err(PhyError::InvalidParameter("output length"))
    );
}

#[test]
fn empty_input_preserves_history_and_reset_clears_it() {
    let zero = Iq32::default();
    let impulse = Iq32 { re: 2.0, im: 3.0 };
    let mut interpolator = Interpolator::new(&[0.0, 0.0, 1.0], 2).unwrap();
    let mut output = [impulse; 2];

    assert_eq!(interpolator.process(&[impulse], &mut output), Ok(2));
    assert_eq!(output, [zero; 2]);
    let mut untouched = [impulse];
    assert_eq!(interpolator.process(&[], &mut untouched), Ok(0));
    assert_eq!(untouched, [impulse]);
    assert_eq!(interpolator.process(&[zero], &mut output), Ok(2));
    assert_eq!(output, [impulse, zero]);

    assert_eq!(interpolator.process(&[impulse], &mut output), Ok(2));
    interpolator.reset();
    assert_eq!(interpolator.process(&[zero], &mut output), Ok(2));
    assert_eq!(output, [zero; 2]);
}
