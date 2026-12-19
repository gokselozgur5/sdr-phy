#![forbid(unsafe_code)]

use sdr_dsp::{DspBlock, Iq32, NcoMixer};

const SENTINEL: Iq32 = Iq32 {
    re: 91.0,
    im: -73.0,
};

fn input() -> [Iq32; 23] {
    std::array::from_fn(|index| Iq32 {
        re: ((index * 5 % 17) as f32 - 7.0) / 9.0,
        im: ((index * 7 % 19) as f32 - 8.0) / 11.0,
    })
}

fn assert_sample(actual: Iq32, expected: Iq32, context: &str, input_index: usize) {
    assert!(
        (actual.re - expected.re).abs() <= 2e-6 && (actual.im - expected.im).abs() <= 2e-6,
        "{context}, input index {input_index}: expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn mixer_matches_absolute_phase() {
    let input = input();
    let (rate, frequency) = (12.5, -2.3);
    let mut mixer = NcoMixer::new(rate, frequency).unwrap();
    let mut output = [SENTINEL; 26];
    assert_eq!(mixer.process(&input, &mut output), Ok(input.len()));
    for (index, sample) in input.iter().enumerate() {
        let (sin, cos) = (std::f64::consts::TAU * index as f64 * frequency / rate).sin_cos();
        let (re, im) = (f64::from(sample.re), f64::from(sample.im));
        let expected = Iq32 {
            re: (re * cos - im * sin) as f32,
            im: (re * sin + im * cos) as f32,
        };
        assert_sample(output[index], expected, "mixer", index);
    }
    assert_eq!(output[input.len()..], [SENTINEL; 3]);
}
