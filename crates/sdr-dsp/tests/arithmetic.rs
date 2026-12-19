use sdr_dsp::Iq32;

#[test]
fn adds_and_multiplies_cartesian_components() {
    let sample = Iq32 { re: 3.0, im: 4.0 };
    let rhs = Iq32 { re: 1.0, im: -2.0 };

    assert_eq!(sample + rhs, Iq32 { re: 4.0, im: 2.0 });
    assert_eq!(sample * rhs, Iq32 { re: 11.0, im: -2.0 });
}

#[test]
fn conjugation_preserves_squared_magnitude() {
    let sample = Iq32 { re: 3.0, im: 4.0 };

    assert_eq!(sample * sample.conj(), Iq32 { re: 25.0, im: 0.0 });
    assert_eq!(sample.norm_sqr(), 25.0);
    assert_eq!(sample.conj().conj(), sample);
}

#[test]
fn handles_zero_and_pure_imaginary_samples() {
    let zero = Iq32::default();
    let i = Iq32 { re: 0.0, im: 1.0 };

    assert_eq!(i + zero, i);
    assert_eq!(i * zero, zero);
    assert_eq!(i * i, Iq32 { re: -1.0, im: 0.0 });
}
