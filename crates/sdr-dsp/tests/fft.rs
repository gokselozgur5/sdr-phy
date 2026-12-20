use sdr_dsp::{DspBlock, Fft, Iq32};
use std::f64::consts::TAU;

fn dft(input: &[Iq32]) -> Vec<Iq32> {
    let n = input.len();
    (0..n)
        .map(|bin| {
            let mut re = 0.0;
            let mut im = 0.0;
            for (index, sample) in input.iter().enumerate() {
                let angle = -TAU * (bin * index) as f64 / n as f64;
                let (sin, cos) = angle.sin_cos();
                re += f64::from(sample.re) * cos - f64::from(sample.im) * sin;
                im += f64::from(sample.re) * sin + f64::from(sample.im) * cos;
            }
            Iq32 {
                re: re as f32,
                im: im as f32,
            }
        })
        .collect()
}

fn assert_close(actual: &[Iq32], expected: &[Iq32]) {
    assert_eq!(actual.len(), expected.len());
    for (got, want) in actual.iter().zip(expected) {
        assert!((got.re - want.re).abs() <= 3e-5, "{got:?} vs {want:?}");
        assert!((got.im - want.im).abs() <= 3e-5, "{got:?} vs {want:?}");
    }
}

fn transform(len: usize, input: &[Iq32]) -> Vec<Iq32> {
    let mut fft = Fft::new(len).unwrap();
    let mut output = vec![Iq32::default(); len];
    assert_eq!(fft.process(input, &mut output), Ok(len));
    output
}

#[test]
fn impulses_match_direct_dft() {
    let len = 16;
    let mut impulse = vec![Iq32::default(); len];
    impulse[0] = Iq32 { re: 1.0, im: 0.0 };
    assert_close(&transform(len, &impulse), &dft(&impulse));
}
