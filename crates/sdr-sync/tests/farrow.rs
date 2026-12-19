use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::farrow::CubicFarrow;

#[test]
fn integer_positions_return_the_selected_sample_exactly() {
    let large = Iq32 {
        re: f32::MAX,
        im: -f32::MAX,
    };
    let first = Iq32 { re: 1.0, im: -2.0 };
    let second = Iq32 { re: -3.0, im: 4.0 };
    let input = [large, first, second, large];

    for (fraction, expected) in [(0.0, first), (1.0, second)] {
        let mut filter = CubicFarrow::new(fraction).unwrap();
        let mut output = [Iq32::default()];
        assert_eq!(filter.process(&input, &mut output), Ok(1));
        assert_eq!(output, [expected]);
    }
}

fn polynomial(x: f32) -> Iq32 {
    Iq32 {
        re: x.powi(3) - 2.0 * x + 1.0,
        im: -0.5 * x.powi(3) + 3.0 * x.powi(2) - 4.0,
    }
}

#[test]
fn reproduces_complex_polynomials_across_every_split() {
    let input = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0].map(polynomial);
    let sentinel = Iq32 {
        re: -99.0,
        im: 99.0,
    };
    for fraction in [0.0, 0.25, 0.5, 0.75, 1.0] {
        for split in 0..=input.len() {
            let mut filter = CubicFarrow::new(fraction).unwrap();
            let mut output = [sentinel; 4];
            let first_count = split.saturating_sub(3);
            assert_eq!(
                filter.process(&input[..split], &mut output[..first_count]),
                Ok(first_count)
            );
            assert_eq!(output[first_count..], [sentinel; 4][first_count..]);
            assert_eq!(
                filter.process(&input[split..], &mut output[first_count..]),
                Ok(3 - first_count)
            );
            for (index, sample) in output[..3].iter().enumerate() {
                let expected = polynomial(1.0 + index as f32 + fraction);
                assert!((sample.re - expected.re).abs() < 1e-5);
                assert!((sample.im - expected.im).abs() < 1e-5);
            }
            assert_eq!(output[3], sentinel);
        }
    }
}
