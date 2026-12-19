use sdr_channel::skew::SampleSkew;
use sdr_dsp::{DspBlock, Iq32};

fn ramp(len: usize) -> Vec<Iq32> {
    (0..len)
        .map(|index| Iq32 {
            re: index as f32,
            im: -(index as f32),
        })
        .collect()
}

#[test]
fn opposite_drift_matches_ramp_and_count_reference() {
    let input = ramp(10_001);
    for ppm in [-200, 0, 200] {
        let expected_count = match ppm {
            -200 => 9_999,
            0 => 10_001,
            200 => 10_003,
            _ => unreachable!(),
        };
        let mut skew = SampleSkew::new(ppm).unwrap();
        let mut output = vec![Iq32::default(); 10_003];
        let count = skew.process(&input, &mut output).unwrap();
        assert_eq!(count, expected_count);
        let rate = 1.0 + f64::from(ppm) / 1_000_000.0;
        for (index, sample) in output[..count].iter().enumerate() {
            let time = (index as f64 / rate) as f32;
            assert_eq!(
                *sample,
                Iq32 {
                    re: time,
                    im: -time
                }
            );
        }
        assert_eq!(output[count - 1], input[input.len() - 1]);
    }
}

#[test]
fn long_runs_match_across_chunk_boundaries() {
    let input = ramp(150_001);
    for ppm in [-333, 333] {
        let mut whole = SampleSkew::new(ppm).unwrap();
        let mut expected = vec![Iq32::default(); 151_000];
        let count = whole.process(&input, &mut expected).unwrap();
        let reference_count = 1 + (input.len() - 1) as u64 * (1_000_000 + ppm) as u64 / 1_000_000;
        assert_eq!(count as u64, reference_count);

        let mut split = SampleSkew::new(ppm).unwrap();
        let mut output = [Iq32::default(); 260];
        let mut offset = 0;
        let (start, rest) = input.split_at(2);
        for chunk in start.chunks(1).chain(rest.chunks(257)) {
            assert_eq!(split.process(&[], &mut []).unwrap(), 0);
            let written = split.process(chunk, &mut output).unwrap();
            assert_eq!(output[..written], expected[offset..offset + written]);
            offset += written;
        }
        assert_eq!(offset, count);
    }
}
