use sdr_dsp::{Decimator, DspBlock, Iq32, PhyError};

fn real(re: f32) -> Iq32 {
    Iq32 { re, im: 0.0 }
}

#[test]
fn retains_causal_outputs_at_indices_zero_and_two() {
    let mut decimator = Decimator::new(&[1.0, 2.0, -1.0], 2).unwrap();
    let input = [1.0, 2.0, 0.0, 0.0].map(real);
    let mut output = [real(99.0); 3];
    assert_eq!(decimator.process(&input, &mut output), Ok(2));
    assert_eq!(output, [1.0, 3.0, 99.0].map(real));
}

#[test]
fn history_wraps_at_every_position() {
    let mut decimator = Decimator::new(&[1.0, 2.0, 4.0], 2).unwrap();
    let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0].map(real);
    let mut output = [real(0.0); 5];
    assert_eq!(decimator.process(&input, &mut output), Ok(5));
    assert_eq!(output, [1.0, 11.0, 25.0, 39.0, 53.0].map(real));
}

fn direct_convolution(input: &[Iq32], taps: &[f32], index: usize) -> Iq32 {
    let mut sum = Iq32::default();
    for (lag, &tap) in taps.iter().take(index + 1).enumerate() {
        sum.re += tap * input[index - lag].re;
        sum.im += tap * input[index - lag].im;
    }
    sum
}

#[test]
fn uneven_complex_chunks_match_direct_convolution() {
    let taps = [0.25, -0.7, 0.1, 0.4, -0.5];
    let input: [Iq32; 31] = std::array::from_fn(|index| Iq32 {
        re: ((index * 3 % 17) as f32 - 8.0) / 8.0,
        im: ((index * 7 % 19) as f32 - 9.0) / 9.0,
    });
    for factor in [1, 2, 3] {
        let mut decimator = Decimator::new(&taps, factor).unwrap();
        let mut start = 0;
        for len in [2, 1, 0, 5, 23] {
            let end = start + len;
            let indices = (start..end).filter(|index| index % factor == 0);
            let expected: Vec<_> = indices
                .map(|index| direct_convolution(&input, &taps, index))
                .collect();
            let mut actual = vec![Iq32::default(); expected.len()];
            assert_eq!(decimator.output_len(len), expected.len());
            assert_eq!(
                decimator.process(&input[start..end], &mut actual),
                Ok(expected.len())
            );
            for (actual, expected) in actual.iter().zip(expected) {
                assert!((actual.re - expected.re).abs() <= 1e-5);
                assert!((actual.im - expected.im).abs() <= 1e-5);
            }
            start = end;
        }
    }
}

#[test]
fn short_output_is_atomic_and_zero_output_chunks_advance_history() {
    let mut decimator = Decimator::new(&[1.0, 2.0, -1.0], 2).unwrap();
    let mut output = [real(0.0)];
    assert_eq!(decimator.process(&[real(1.0)], &mut output), Ok(1));
    output.fill(real(99.0));
    assert_eq!(
        decimator.process(&[2.0, 0.0, 0.0, 0.0].map(real), &mut output),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(output, [real(99.0)]);
    assert_eq!(decimator.process(&[real(2.0)], &mut []), Ok(0));
    assert_eq!(decimator.process(&[real(0.0)], &mut output), Ok(1));
    assert_eq!(output, [real(3.0)]);

    decimator.reset();
    assert_eq!(decimator.process(&[real(4.0)], &mut output), Ok(1));
    assert_eq!(output, [real(4.0)]);
}

#[test]
fn rejects_invalid_factor_and_taps() {
    assert!(matches!(
        Decimator::new(&[1.0], 0),
        Err(PhyError::InvalidParameter("factor"))
    ));
    for taps in [&[][..], &[f32::NAN][..], &[f32::INFINITY][..]] {
        assert!(matches!(
            Decimator::new(taps, 2),
            Err(PhyError::InvalidParameter("taps"))
        ));
    }
}

#[test]
fn extreme_factor_and_input_length_do_not_overflow() {
    let mut decimator = Decimator::new(&[1.0, 0.5], usize::MAX - 1).unwrap();
    assert_eq!(decimator.output_len(usize::MAX), 2);
    let mut output = [real(0.0)];
    assert_eq!(decimator.process(&[real(2.0)], &mut output), Ok(1));
    assert_eq!(output, [real(2.0)]);
    assert_eq!(decimator.output_len(usize::MAX - 2), 0);
    assert_eq!(decimator.output_len(usize::MAX - 1), 1);
}
