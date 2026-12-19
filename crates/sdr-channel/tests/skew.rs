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
