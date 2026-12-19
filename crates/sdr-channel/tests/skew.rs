use sdr_channel::skew::SampleSkew;
use sdr_dsp::{DspBlock, Iq32, PhyError};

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

#[test]
fn short_output_preserves_pending_interpolation_and_reset_replays() {
    let input = ramp(3);
    let mut skew = SampleSkew::new(333).unwrap();
    let sentinel = Iq32 { re: 7.0, im: 8.0 };
    let mut output = [sentinel; 4];
    assert_eq!(skew.process(&input[..1], &mut output).unwrap(), 1);
    output[0] = sentinel;
    assert_eq!(
        skew.process(&input[1..], &mut output[..1]),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(output, [sentinel; 4]);
    assert_eq!(skew.process(&input[1..], &mut output[1..]).unwrap(), 2);
    assert_eq!(output[3], sentinel);

    skew.reset();
    let mut replay = [sentinel; 4];
    assert_eq!(skew.process(&input, &mut replay).unwrap(), 3);
    assert_eq!(replay[0], input[0]);
    assert_eq!(replay[1..], output[1..]);
}

#[test]
fn rejects_nonpositive_output_clock_rates() {
    for ppm in [i32::MIN, -1_000_000] {
        assert!(matches!(
            SampleSkew::new(ppm),
            Err(PhyError::InvalidParameter(_))
        ));
    }
    assert!(SampleSkew::new(-999_999).is_ok());
}
