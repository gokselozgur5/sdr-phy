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
