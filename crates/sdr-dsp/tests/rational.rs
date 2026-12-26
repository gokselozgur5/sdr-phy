use sdr_dsp::{DspBlock, Iq32, PhyError, RationalResampler};

fn samples(values: &[i16]) -> Vec<Iq32> {
    values
        .iter()
        .map(|&v| Iq32 {
            re: f32::from(v),
            im: f32::from(-2 * v),
        })
        .collect()
}

fn run(resampler: &mut RationalResampler, input: &[Iq32], chunks: &[usize]) -> Vec<Iq32> {
    let mut rest = input;
    let mut collected = Vec::new();
    for &len in chunks {
        let (chunk, tail) = rest.split_at(len);
        rest = tail;
        let mut output = vec![Iq32::default(); resampler.output_len(len).unwrap()];
        assert_eq!(resampler.process(chunk, &mut output), Ok(output.len()));
        collected.extend(output);
    }
    assert!(rest.is_empty());
    collected
}

#[test]
fn fragmented_input_keeps_the_decimation_phase() {
    let input = samples(&[1, 2, 3, 4]);
    let expected = samples(&[1, 1, 2, 3, 3, 4]);
    for chunks in [&[4][..], &[1, 0, 3]] {
        let mut resampler = RationalResampler::new(&[1.0; 3], 3, &[1.0], 2).unwrap();
        assert_eq!(run(&mut resampler, &input, chunks), expected, "{chunks:?}");
    }
}

/// Direct-form FIR over the whole recording, with zero initial history.
fn filtered(taps: &[f32], input: &[Iq32]) -> Vec<Iq32> {
    (0..input.len())
        .map(|n| {
            let mut sum = Iq32::default();
            for (&tap, sample) in taps.iter().zip(input[..=n].iter().rev()) {
                sum.re += tap * sample.re;
                sum.im += tap * sample.im;
            }
            sum
        })
        .collect()
}

#[test]
fn three_to_two_conversions_match_the_explicit_oracle() {
    let up_taps = [2.0, -3.0, 5.0, 7.0, -11.0];
    let down_taps = [1.0, 4.0, -2.0, 3.0];
    let input = samples(&[3, -1, 4, 1, -5, 9, 2, -6, 5, 3, 5, -8]);
    for (up, down) in [(3, 2), (2, 3), (1, 5)] {
        let mut stuffed = vec![Iq32::default(); input.len() * up];
        for (slot, &sample) in stuffed.iter_mut().step_by(up).zip(&input) {
            *slot = sample;
        }
        let expected: Vec<_> = filtered(&down_taps, &filtered(&up_taps, &stuffed))
            .into_iter()
            .step_by(down)
            .collect();
        for chunks in [&[12][..], &[1; 12], &[5, 0, 1, 2, 0, 4]] {
            let mut resampler = RationalResampler::new(&up_taps, up, &down_taps, down).unwrap();
            let actual = run(&mut resampler, &input, chunks);
            assert_eq!(actual, expected, "{up}/{down} {chunks:?}");
        }
    }
}

#[test]
fn short_output_advances_neither_stage_and_reset_clears_both() {
    let input = samples(&[1, 2, 3]);
    let build = || RationalResampler::new(&[1.0; 4], 3, &[1.0, 1.0], 2).unwrap();
    let mut resampler = build();
    let expected = run(&mut resampler, &input, &[3]);
    resampler.reset();

    let mut short = samples(&[7; 4]);
    assert_eq!(
        resampler.process(&input, &mut short),
        Err(PhyError::BufferTooSmall {
            required: 5,
            provided: 4,
        })
    );
    assert_eq!(short, samples(&[7; 4]));
    assert_eq!(run(&mut resampler, &input, &[3]), expected);

    resampler.reset();
    assert_eq!(run(&mut resampler, &input, &[3]), expected);
}

#[test]
fn rejects_invalid_stage_configuration() {
    let invalid = |up_taps: &[f32], up, down_taps: &[f32], down| {
        RationalResampler::new(up_taps, up, down_taps, down).err()
    };
    let factor = Some(PhyError::InvalidParameter("factor"));
    let taps = Some(PhyError::InvalidParameter("taps"));
    assert_eq!(invalid(&[1.0], 0, &[1.0], 1), factor);
    assert_eq!(invalid(&[1.0], 1, &[1.0], 0), factor);
    assert_eq!(invalid(&[1.0], usize::MAX, &[1.0], 1), factor);
    assert_eq!(invalid(&[], 1, &[1.0], 1), taps);
    assert_eq!(invalid(&[1.0], 1, &[f32::NAN], 1), taps);
}
