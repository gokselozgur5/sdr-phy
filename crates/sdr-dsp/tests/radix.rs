use sdr_dsp::{DspBlock, Fft, Iq32, PhyError};
use std::f64::consts::TAU;

fn assert_matches_dft(actual: &[Iq32], input: &[Iq32], inverse: bool) {
    let len = input.len();
    assert_eq!(actual.len(), len);
    let sign = if inverse { 1.0 } else { -1.0 };
    let scale = if inverse { 1.0 / len as f64 } else { 1.0 };

    for (bin, got) in actual.iter().enumerate() {
        let mut re = 0.0;
        let mut im = 0.0;
        for (index, sample) in input.iter().enumerate() {
            let angle = sign * TAU * (bin * index) as f64 / len as f64;
            let (sin, cos) = angle.sin_cos();
            re += f64::from(sample.re) * cos - f64::from(sample.im) * sin;
            im += f64::from(sample.re) * sin + f64::from(sample.im) * cos;
        }
        assert!(
            (f64::from(got.re) - re * scale).abs() <= 3e-5
                && (f64::from(got.im) - im * scale).abs() <= 3e-5,
            "len {len}, inverse {inverse}, bin {bin}: {got:?} vs ({}, {})",
            re * scale,
            im * scale,
        );
    }
}

#[test]
fn power_of_four_and_mixed_lengths_match_scalar_dft() {
    for len in [1, 2, 4, 8, 16, 32, 64, 128] {
        let input: Vec<_> = (0..len)
            .map(|index| Iq32 {
                re: ((index * 13 + 3) % 29) as f32 / 16.0 - 1.0,
                im: ((index * index + 7 * index + 5) % 31) as f32 / 16.0 - 1.0,
            })
            .collect();
        let mut output = vec![Iq32::default(); len];
        assert_eq!(Fft::new(len).unwrap().process(&input, &mut output), Ok(len));
        assert_matches_dft(&output, &input, false);
        assert_eq!(
            Fft::inverse(len).unwrap().process(&input, &mut output),
            Ok(len)
        );
        assert_matches_dft(&output, &input, true);
    }
}

#[test]
fn asymmetric_complex_input_preserves_bin_order_after_short_output() {
    for len in [16, 32] {
        // At index one, a complex impulse gives distinct values in every bin.
        let mut input = vec![Iq32::default(); len];
        input[1] = Iq32 { re: 0.75, im: -0.5 };
        let sentinel = Iq32 { re: 9.0, im: -4.0 };
        let mut fft = Fft::new(len).unwrap();
        let mut output = vec![sentinel; len + 1];
        assert_eq!(
            fft.process(&input, &mut output[..len - 1]),
            Err(PhyError::BufferTooSmall {
                required: len,
                provided: len - 1,
            })
        );
        assert!(output.iter().all(|&sample| sample == sentinel));
        assert_eq!(fft.process(&input, &mut output), Ok(len));
        assert_matches_dft(&output[..len], &input, false);
        assert_eq!(output[len], sentinel);
    }
}
