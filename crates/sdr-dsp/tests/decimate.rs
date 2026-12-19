use sdr_dsp::{Decimator, DspBlock, Iq32};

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
