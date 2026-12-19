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

fn check_chunks(
    block: &mut impl DspBlock<In = Iq32, Out = Iq32>,
    input: &[Iq32],
    expected: &[(usize, Iq32)],
    chunks: &[usize],
    context: &str,
) -> Vec<Iq32> {
    let mut produced = Vec::with_capacity(expected.len());
    let mut start = 0;
    for &len in chunks {
        let end = start + len;
        let first = expected.partition_point(|&(index, _)| index < start);
        let last = expected.partition_point(|&(index, _)| index < end);
        let expected = &expected[first..last];
        let mut output = vec![SENTINEL; expected.len() + 3];
        let chunk = &input[start..end];
        assert_eq!(
            block.process(chunk, &mut output),
            Ok(expected.len()),
            "{context}, input range {start}..{end}: {chunk:?}"
        );
        for (&actual, &(index, reference)) in output.iter().zip(expected) {
            assert_sample(actual, reference, context, index);
        }
        assert_eq!(
            output[expected.len()..],
            [SENTINEL; 3],
            "{context}, input range {start}..{end}"
        );
        produced.extend_from_slice(&output[..expected.len()]);
        start = end;
    }
    assert_eq!(start, input.len(), "{context}");
    produced
}

fn check_stream<B: DspBlock<In = Iq32, Out = Iq32>>(
    make: impl Fn() -> B,
    input: &[Iq32],
    expected: &[(usize, Iq32)],
    name: &str,
) {
    let fresh = check_chunks(
        &mut make(),
        input,
        expected,
        &[input.len()],
        &format!("{name} fresh"),
    );

    let chunked = check_chunks(
        &mut make(),
        input,
        expected,
        &[0, 1, 1, 0, 5, 3, 13, 0],
        &format!("{name} chunked"),
    );

    // Two inputs leave filter history and an incomplete decimation group.
    let mut restarted = make();
    let prefix = &input[..2];
    let _ = check_chunks(
        &mut restarted,
        prefix,
        expected,
        &[2],
        &format!("{name} before reset"),
    );
    restarted.reset();
    let reset = check_chunks(
        &mut restarted,
        input,
        expected,
        &[input.len()],
        &format!("{name} after reset"),
    );
    for (mode, output) in [("chunked", chunked), ("after reset", reset)] {
        for (index, (&actual, &baseline)) in output.iter().zip(&fresh).enumerate() {
            let (input_index, _) = expected[index];
            assert_eq!(
                actual, baseline,
                "{name} {mode}, input index {input_index}, output index {index}"
            );
        }
    }
}

#[test]
fn mixer_matches_absolute_phase() {
    let input = input();
    let (rate, frequency) = (12.5, -2.3);
    let mut expected_outputs = Vec::new();
    for (index, sample) in input.iter().enumerate() {
        let (sin, cos) = (std::f64::consts::TAU * index as f64 * frequency / rate).sin_cos();
        let (re, im) = (f64::from(sample.re), f64::from(sample.im));
        let expected = Iq32 {
            re: (re * cos - im * sin) as f32,
            im: (re * sin + im * cos) as f32,
        };
        expected_outputs.push((index, expected));
    }
    let make = || NcoMixer::new(rate, frequency).unwrap();
    check_stream(make, &input, &expected_outputs, "mixer");
}

const TAPS: [f32; 7] = [0.27, -0.43, 0.18, 0.61, -0.32, 0.13, -0.09];

fn convolve(input: &[Iq32], index: usize) -> Iq32 {
    let (mut re, mut im) = (0.0, 0.0);
    for (&tap, sample) in TAPS.iter().zip(input[..=index].iter().rev()) {
        re += f64::from(tap) * f64::from(sample.re);
        im += f64::from(tap) * f64::from(sample.im);
    }
    Iq32 {
        re: re as f32,
        im: im as f32,
    }
}

#[test]
fn fir_stream_matches_direct_convolution() {
    let input = input();
    let expected: Vec<_> = (0..input.len())
        .map(|index| (index, convolve(&input, index)))
        .collect();
    check_stream(
        || sdr_dsp::Fir::new(&TAPS).unwrap(),
        &input,
        &expected,
        "FIR",
    );
}

#[test]
fn decimator_stream_matches_strided_convolution() {
    let input = input();
    let factor = 3;
    let expected: Vec<_> = (0..input.len())
        .step_by(factor)
        .map(|index| (index, convolve(&input, index)))
        .collect();
    check_stream(
        || sdr_dsp::Decimator::new(&TAPS, factor).unwrap(),
        &input,
        &expected,
        "decimator",
    );
}

#[test]
fn interpolator_stream_matches_zero_stuffed_convolution() {
    let input = input();
    for factor in [3, 8] {
        let mut expanded = vec![Iq32::default(); input.len() * factor];
        for (slot, &sample) in expanded.iter_mut().step_by(factor).zip(&input) {
            *slot = sample;
        }
        let expected: Vec<_> = (0..expanded.len())
            .map(|index| (index / factor, convolve(&expanded, index)))
            .collect();
        check_stream(
            || sdr_dsp::Interpolator::new(&TAPS, factor).unwrap(),
            &input,
            &expected,
            &format!("interpolator factor {factor}"),
        );
    }
}
