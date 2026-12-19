use sdr_dsp::{DspBlock, Iq32, PhyError};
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

#[test]
fn short_buffer_preserves_history_and_output() {
    let input = [0.0, 1.0, 2.0, 3.0, 4.0].map(polynomial);
    let mut filter = CubicFarrow::new(0.5).unwrap();
    assert_eq!(filter.process(&input[..2], &mut []), Ok(0));

    let sentinel = Iq32 {
        re: -99.0,
        im: 99.0,
    };
    let mut output = [sentinel; 2];
    assert_eq!(
        filter.process(&input[2..], &mut output[..1]),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(output, [sentinel; 2]);
    assert_eq!(filter.process(&[], &mut output), Ok(0));
    assert_eq!(output, [sentinel; 2]);
    assert_eq!(filter.process(&input[2..], &mut output), Ok(2));
    assert_eq!(output, [polynomial(1.5), polynomial(2.5)]);
}

#[test]
fn reset_requires_a_fresh_neighborhood_and_retains_fraction() {
    let input = [4.0, 5.0, 6.0, 7.0].map(polynomial);
    let mut filter = CubicFarrow::new(0.5).unwrap();
    let mut output = [Iq32::default()];
    assert_eq!(filter.process(&[Iq32::default(); 4], &mut output), Ok(1));

    filter.reset();
    assert_eq!(filter.process(&input[..3], &mut []), Ok(0));
    assert_eq!(filter.process(&input[3..], &mut output), Ok(1));
    assert_eq!(output, [polynomial(5.5)]);
}

#[test]
fn rejects_invalid_fractions() {
    for fraction in [-0.1, 1.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(matches!(
            CubicFarrow::new(fraction),
            Err(PhyError::InvalidParameter("fraction"))
        ));
    }
}

#[test]
fn fraction_updates_preserve_sample_history() {
    let input = [0.0, 1.0, 2.0, 3.0, 4.0].map(polynomial);
    let mut filter = CubicFarrow::new(0.0).unwrap();
    assert_eq!(filter.process(&input[..3], &mut []), Ok(0));

    filter.set_fraction(0.5).unwrap();
    let mut output = [Iq32::default()];
    assert_eq!(filter.process(&input[3..4], &mut output), Ok(1));
    assert_eq!(output, [polynomial(1.5)]);

    assert_eq!(
        filter.set_fraction(f32::NAN),
        Err(PhyError::InvalidParameter("fraction"))
    );
    assert_eq!(filter.process(&input[4..], &mut output), Ok(1));
    assert_eq!(output, [polynomial(2.5)]);
}
