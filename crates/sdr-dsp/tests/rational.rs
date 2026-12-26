use sdr_dsp::{DspBlock, Iq32, RationalResampler};

fn samples(values: &[i16]) -> Vec<Iq32> {
    values
        .iter()
        .map(|&v| Iq32 {
            re: f32::from(v),
            im: f32::from(-2 * v),
        })
        .collect()
}

fn run(resampler: &mut RationalResampler, input: &[Iq32], chunks: &[usize]) -> Vec<Iq32> {
    let mut rest = input;
    let mut collected = Vec::new();
    for &len in chunks {
        let (chunk, tail) = rest.split_at(len);
        rest = tail;
        let mut output = vec![Iq32::default(); resampler.output_len(len).unwrap()];
        assert_eq!(resampler.process(chunk, &mut output), Ok(output.len()));
        collected.extend(output);
    }
    assert!(rest.is_empty());
    collected
}

#[test]
fn fragmented_input_keeps_the_decimation_phase() {
    let input = samples(&[1, 2, 3, 4]);
    let expected = samples(&[1, 1, 2, 3, 3, 4]);
    for chunks in [&[4][..], &[1, 0, 3]] {
        let mut resampler = RationalResampler::new(&[1.0; 3], 3, &[1.0], 2).unwrap();
        assert_eq!(run(&mut resampler, &input, chunks), expected, "{chunks:?}");
    }
}
