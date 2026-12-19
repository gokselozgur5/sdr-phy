use sdr_dsp::{DspBlock, Fir, Iq32, PhyError};

fn real(value: f32) -> Iq32 {
    Iq32 { re: value, im: 0.0 }
}

fn imaginary(value: f32) -> Iq32 {
    Iq32 { re: 0.0, im: value }
}

#[test]
fn asymmetric_taps_are_applied_newest_first() {
    let mut fir = Fir::new(&[1.0, 2.0, -1.0]).unwrap();
    let input = [1.0, 2.0, 0.0, 0.0].map(real);
    let mut output = [real(99.0); 5];

    assert_eq!(fir.process(&input, &mut output), Ok(4));
    assert_eq!(output, [1.0, 4.0, 3.0, -2.0, 99.0].map(real));
}

#[test]
fn imaginary_history_survives_a_split_and_drains_with_explicit_zeros() {
    let mut fir = Fir::new(&[1.0, 2.0, -1.0]).unwrap();
    let input = [1.0, 2.0, 0.0, 0.0].map(imaginary);
    let mut output = [imaginary(99.0); 4];

    assert_eq!(fir.process(&input[..1], &mut output[..1]), Ok(1));
    assert_eq!(fir.process(&[], &mut output[1..]), Ok(0));
    assert_eq!(output, [1.0, 99.0, 99.0, 99.0].map(imaginary));
    assert_eq!(fir.process(&input[1..], &mut output[1..]), Ok(3));
    assert_eq!(output, [1.0, 4.0, 3.0, -2.0].map(imaginary));
}

#[test]
fn short_output_preserves_destination_and_future_samples() {
    let taps = [1.0, 2.0, -1.0];
    let mut fir = Fir::new(&taps).unwrap();
    let mut reference = Fir::new(&taps).unwrap();
    let mut output = [real(99.0); 1];
    assert_eq!(fir.process(&[real(3.0)], &mut output), Ok(1));
    assert_eq!(reference.process(&[real(3.0)], &mut output), Ok(1));

    output.fill(real(99.0));
    assert_eq!(
        fir.process(&[real(7.0), real(8.0)], &mut output),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(output, [real(99.0)]);

    let zeros = [real(0.0); 3];
    let mut actual = zeros;
    let mut expected = zeros;
    assert_eq!(fir.process(&zeros, &mut actual), Ok(3));
    assert_eq!(reference.process(&zeros, &mut expected), Ok(3));
    assert_eq!(actual, expected);
}

#[test]
fn reset_matches_a_fresh_filter() {
    let taps = [1.0, 2.0, -1.0];
    let mut fir = Fir::new(&taps).unwrap();
    let mut fresh = Fir::new(&taps).unwrap();
    let input = [real(3.0), imaginary(5.0)];
    let mut actual = [Iq32::default(); 2];
    let mut expected = actual;
    assert_eq!(fir.process(&input, &mut actual), Ok(2));

    fir.reset();
    assert_eq!(fir.process(&input, &mut actual), Ok(2));
    assert_eq!(fresh.process(&input, &mut expected), Ok(2));
    assert_eq!(actual, expected);
}

#[test]
fn rejects_empty_and_nonfinite_taps() {
    assert!(matches!(
        Fir::new(&[]),
        Err(PhyError::InvalidParameter("taps"))
    ));
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(matches!(
            Fir::new(&[1.0, invalid]),
            Err(PhyError::InvalidParameter("taps"))
        ));
    }
}

#[test]
fn a_single_tap_scales_both_components() {
    let mut fir = Fir::new(&[-2.0]).unwrap();
    let input = [Iq32 { re: 1.0, im: -3.0 }, Iq32 { re: 4.0, im: 2.0 }];
    let mut output = [Iq32::default(); 2];

    assert_eq!(fir.process(&input, &mut output), Ok(2));
    assert_eq!(
        output,
        [Iq32 { re: -2.0, im: 6.0 }, Iq32 { re: -8.0, im: -4.0 }]
    );
}
