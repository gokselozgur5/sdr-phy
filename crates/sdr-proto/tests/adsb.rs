use sdr_dsp::PhyError;
use sdr_proto::{crc24, decode_frame, AdsbDecoder, AdsbObservation};

const FRAME: [u8; 14] = [
    0x8d, 0x48, 0x40, 0xd6, 0x20, 0x2c, 0xc3, 0x71, 0xc3, 0x2c, 0xe0, 0x57, 0x60, 0x98,
];

fn ppm_fixture(frame: &[u8]) -> Vec<f32> {
    let mut samples = vec![0.0; 16 + frame.len() * 16];
    for &i in &[0usize, 2, 7, 9] {
        samples[i] = 1.0;
    }
    for (i, byte) in frame.iter().enumerate() {
        for bit in 0..8 {
            let one = (byte >> (7 - bit)) & 1 == 1;
            let base = 16 + (i * 8 + bit) * 2;
            samples[base] = if one { 1.0 } else { 0.0 };
            samples[base + 1] = if one { 0.0 } else { 1.0 };
        }
    }
    samples
}

#[test]
fn published_frame_matches_fields_and_parity() {
    let parsed = decode_frame(&FRAME).unwrap();
    assert_eq!(parsed.downlink_format, 17);
    assert_eq!(parsed.capability, 5);
    assert_eq!(parsed.icao, 0x0048_40d6);
    assert_eq!(parsed.type_code, 4);
    assert_eq!(parsed.parity, 0x0057_6098);

    let samples = ppm_fixture(&FRAME);
    let mut decoder = AdsbDecoder::new();
    let mut output = [AdsbObservation {
        downlink_format: 0,
        capability: 0,
        icao: 0,
        type_code: 0,
        parity: 0,
        len: 0,
        bytes: [0; 14],
    }];
    assert_eq!(
        decoder.feed(&samples, &mut output),
        (samples.len(), Ok(Some(1)))
    );
    assert_eq!(output[0], parsed);
}

#[test]
fn rejects_incomplete_windows_and_damaged_frames() {
    let samples = ppm_fixture(&FRAME);
    let mut decoder = AdsbDecoder::new();
    let mut output = [AdsbObservation {
        downlink_format: 0,
        capability: 0,
        icao: 0,
        type_code: 0,
        parity: 0,
        len: 0,
        bytes: [0xa5; 14],
    }];
    let sentinel = output[0];
    assert_eq!(
        decoder.feed(&samples[..samples.len() - 1], &mut output),
        (samples.len() - 1, Ok(None))
    );
    assert_eq!(output[0], sentinel);

    let mut damaged = FRAME;
    damaged[13] ^= 1;
    assert!(matches!(
        decode_frame(&damaged),
        Err(PhyError::CrcMismatch { .. })
    ));
    let bad = ppm_fixture(&damaged);
    let mut decoder = AdsbDecoder::new();
    let (consumed, result) = decoder.feed(&bad, &mut output);
    assert_eq!(consumed, bad.len());
    assert!(matches!(result, Err(PhyError::CrcMismatch { .. })));
    assert_eq!(output[0], sentinel);

    let mut decoder = AdsbDecoder::new();
    assert_eq!(
        decoder.feed(&samples, &mut []),
        (
            samples.len(),
            Err(PhyError::BufferTooSmall {
                required: 1,
                provided: 0
            })
        )
    );
    assert_eq!(decoder.feed(&[], &mut output), (0, Ok(Some(1))));
    assert_eq!(output[0].icao, 0x0048_40d6);
}

#[test]
fn first_byte_manchester_error_resyncs_to_next_frame() {
    let mut stuck = vec![0.0; 32];
    for &i in &[0usize, 2, 7, 9] {
        stuck[i] = 1.0;
    }
    stuck[16..].fill(1.0);
    let mut decoder = AdsbDecoder::new();
    let mut output = [AdsbObservation {
        downlink_format: 0,
        capability: 0,
        icao: 0,
        type_code: 0,
        parity: 0,
        len: 0,
        bytes: [0; 14],
    }];
    let (consumed, result) = decoder.feed(&stuck, &mut output);
    assert_eq!(consumed, stuck.len());
    assert!(matches!(
        result,
        Err(PhyError::InvalidParameter("pulse window"))
    ));

    let samples = ppm_fixture(&FRAME);
    assert_eq!(
        decoder.feed(&samples, &mut output),
        (samples.len(), Ok(Some(1)))
    );
    assert_eq!(output[0].icao, 0x0048_40d6);
}

#[test]
fn rejects_formats_without_an_address_field() {
    let rejected = Err(PhyError::InvalidParameter("downlink format"));
    for df in (0u8..32).filter(|df| !matches!(df, 11 | 17 | 18)) {
        let len = if df < 16 { 7 } else { 14 };
        let mut frame = vec![0u8; len];
        frame[..4].copy_from_slice(&[df << 3, 0xab, 0xcd, 0xef]);
        let parity = crc24(&frame[..len - 3]).to_be_bytes();
        frame[len - 3..].copy_from_slice(&parity[1..]);
        assert_eq!(decode_frame(&frame), rejected, "format {df}");
    }

    let surveillance = [0x20, 0x12, 0x34, 0x56, 0xa3, 0x67, 0x51];
    assert_eq!(decode_frame(&surveillance), rejected);

    let mut damaged = surveillance;
    damaged[6] = 0x50;
    let computed = crc24(&damaged);
    assert_eq!(computed, 0x00ff_f409);
    assert_eq!(
        decode_frame(&damaged),
        Err(PhyError::CrcMismatch {
            expected: 0x00a3_6750,
            computed
        })
    );
}

#[test]
fn accepts_df11_all_call_reply() {
    let mut frame = [0x5d, 0x48, 0x40, 0xd6, 0, 0, 0];
    let parity = crc24(&frame[..4]).to_be_bytes();
    frame[4..].copy_from_slice(&parity[1..]);
    assert_eq!(frame[4..], [0xf8, 0x74, 0x0f]);
    let parsed = decode_frame(&frame).unwrap();
    assert_eq!(parsed.downlink_format, 11);
    assert_eq!(parsed.capability, 5);
    assert_eq!(parsed.icao, 0x0048_40d6);
    assert_eq!(parsed.len, 7);
}

#[test]
fn accepts_df18_extended_squitter() {
    let mut frame = [0u8; 14];
    frame[..4].copy_from_slice(&[0x90, 0x48, 0x40, 0xd6]);
    let parity = crc24(&frame[..11]).to_be_bytes();
    frame[11..].copy_from_slice(&parity[1..]);
    assert_eq!(frame[11..], [0xd0, 0x23, 0x72]);
    let parsed = decode_frame(&frame).unwrap();
    assert_eq!(parsed.downlink_format, 18);
    assert_eq!(parsed.capability, 0);
    assert_eq!(parsed.icao, 0x0048_40d6);
    assert_eq!(parsed.type_code, 0);
    assert_eq!(parsed.len, 14);
}

#[test]
fn rejects_the_all_zero_frame() {
    let rejected = PhyError::InvalidParameter("downlink format");
    assert_eq!(decode_frame(&[0u8; 7]), Err(rejected));

    let samples = ppm_fixture(&[0u8; 7]);
    let mut decoder = AdsbDecoder::new();
    let mut output = [AdsbObservation {
        downlink_format: 0,
        capability: 0,
        icao: 0,
        type_code: 0,
        parity: 0,
        len: 0,
        bytes: [0xa5; 14],
    }];
    let sentinel = output[0];
    assert_eq!(
        decoder.feed(&samples, &mut output),
        (samples.len(), Err(rejected))
    );
    assert_eq!(samples.len(), 128);
    assert_eq!(output[0], sentinel);
}

/// Feeds `input` and calls again after every result until nothing is left.
fn drain(input: &[f32]) -> Vec<AdsbObservation> {
    let mut decoder = AdsbDecoder::new();
    let mut output = [decode_frame(&FRAME).unwrap()];
    let mut found = Vec::new();
    let mut at = 0;
    for _ in 0..=input.len() {
        let (consumed, result) = decoder.feed(&input[at..], &mut output);
        at += consumed;
        match result {
            Ok(Some(_)) => found.push(output[0]),
            Ok(None) if at == input.len() => return found,
            _ => {}
        }
    }
    panic!("decoder did not drain the input");
}

#[test]
fn cut_frame_does_not_hide_the_next_one() {
    for gap in [0, 20, 100] {
        let mut input = ppm_fixture(&FRAME[..2]);
        input.resize(input.len() + gap, 0.0);
        input.extend(ppm_fixture(&FRAME));
        assert_eq!(drain(&input), [decode_frame(&FRAME).unwrap()], "gap {gap}");
    }
}

#[test]
fn cut_frame_does_not_hide_a_short_reply() {
    let reply = [0x5d, 0x48, 0x40, 0xd6, 0xf8, 0x74, 0x0f];
    let mut input = ppm_fixture(&FRAME[..2]);
    input.extend(ppm_fixture(&reply));
    input.resize(input.len() + 64, 0.0);
    assert_eq!(input.len(), 240);
    let mut decoder = AdsbDecoder::new();
    let mut output = [decode_frame(&FRAME).unwrap()];
    assert_eq!(
        decoder.feed(&input, &mut output),
        (240, Err(PhyError::InvalidParameter("pulse window")))
    );
    assert_eq!(decoder.feed(&[], &mut output), (0, Ok(Some(1))));
    assert_eq!(output[0].downlink_format, 11);
    assert_eq!(output[0].icao, 0x0048_40d6);
}

#[test]
fn finish_finds_a_reply_behind_a_cut_frame() {
    let reply = [0x5d, 0x48, 0x40, 0xd6, 0xf8, 0x74, 0x0f];
    let mut input = ppm_fixture(&FRAME[..2]);
    input.extend(ppm_fixture(&reply));
    let mut decoder = AdsbDecoder::new();
    let mut output = [decode_frame(&FRAME).unwrap()];
    assert_eq!(decoder.feed(&input, &mut output), (176, Ok(None)));
    assert_eq!(decoder.finish(&mut output), Ok(Some(1)));
    assert_eq!(output[0].downlink_format, 11);
    assert_eq!(output[0].icao, 0x0048_40d6);
    assert_eq!(decoder.finish(&mut output), Ok(None));

    let mut decoder = AdsbDecoder::new();
    let whole = ppm_fixture(&FRAME);
    assert_eq!(
        decoder.feed(&whole, &mut output),
        (whole.len(), Ok(Some(1)))
    );
    assert_eq!(decoder.finish(&mut output), Ok(None));
}

#[test]
fn finish_keeps_an_observation_that_does_not_fit() {
    let reply = [0x5d, 0x48, 0x40, 0xd6, 0xf8, 0x74, 0x0f];
    let small = Err(PhyError::BufferTooSmall {
        required: 1,
        provided: 0,
    });
    let mut input = ppm_fixture(&FRAME[..2]);
    input.extend(ppm_fixture(&reply));
    let mut decoder = AdsbDecoder::new();
    let mut output = [decode_frame(&FRAME).unwrap()];
    assert_eq!(decoder.feed(&input, &mut output), (176, Ok(None)));
    assert_eq!(decoder.finish(&mut []), small);
    assert_eq!(decoder.finish(&mut []), small);
    assert_eq!(decoder.finish(&mut output), Ok(Some(1)));
    assert_eq!(output[0].downlink_format, 11);
    assert_eq!(output[0].icao, 0x0048_40d6);
    assert_eq!(decoder.finish(&mut output), Ok(None));

    let input = ppm_fixture(&reply);
    let mut decoder = AdsbDecoder::new();
    let mut output = [decode_frame(&FRAME).unwrap()];
    assert_eq!(decoder.feed(&input, &mut []), (input.len(), small));
    assert_eq!(decoder.finish(&mut output), Ok(Some(1)));
    assert_eq!(output[0].downlink_format, 11);
    assert_eq!(output[0].icao, 0x0048_40d6);
    assert_eq!(decoder.finish(&mut output), Ok(None));
}

#[test]
fn repeated_false_preambles_are_consumed() {
    let input = ppm_fixture(&[]).repeat(64);
    assert!(drain(&input).is_empty());
}

#[test]
fn weak_pulses_decode() {
    let parsed = decode_frame(&FRAME).unwrap();
    let scaled = |k: f32| {
        ppm_fixture(&FRAME)
            .iter()
            .map(|s| s * k)
            .collect::<Vec<_>>()
    };
    for (scale, threshold) in [(0.3, 0.15), (3.0, 1.5)] {
        let mut decoder = AdsbDecoder::with_threshold(threshold).unwrap();
        let mut output = [parsed];
        // The second pass shows that reset keeps the threshold.
        for _ in 0..2 {
            let input = scaled(scale);
            let result = decoder.feed(&input, &mut output);
            assert_eq!(result, (input.len(), Ok(Some(1))), "scale {scale}");
            assert_eq!(output[0], parsed);
            decoder.reset();
        }
    }
    assert!(drain(&scaled(0.3)).is_empty());
    for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert!(matches!(
            AdsbDecoder::with_threshold(bad),
            Err(PhyError::InvalidParameter("threshold"))
        ));
    }
}
