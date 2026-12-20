use sdr_proto::{AdsbDecoder, AdsbObservation};

// Published 8D4840D6202CC371C32CE0576098.
const FRAME: [u8; 14] = [
    0x8d, 0x48, 0x40, 0xd6, 0x20, 0x2c, 0xc3, 0x71, 0xc3, 0x2c, 0xe0, 0x57, 0x60, 0x98,
];

fn ppm_recording(frame: &[u8]) -> Vec<f32> {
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

fn padded(prefix: usize, trailing: usize) -> Vec<f32> {
    let mut samples = vec![0.0; prefix];
    samples.extend(ppm_recording(&FRAME));
    samples.resize(samples.len() + trailing, 0.0);
    samples
}

fn drain(decoder: &mut AdsbDecoder, samples: &[f32]) -> Vec<AdsbObservation> {
    let mut found = Vec::new();
    let mut offset = 0usize;
    let mut output = [AdsbObservation {
        downlink_format: 0,
        capability: 0,
        icao: 0,
        type_code: 0,
        parity: 0,
        len: 0,
        bytes: [0; 14],
    }];
    while offset < samples.len() {
        let (used, result) = decoder.feed(&samples[offset..], &mut output);
        offset += used;
        match result {
            Ok(Some(1)) => found.push(output[0]),
            Ok(None) => assert!(used > 0),
            other => panic!("unexpected drain result {other:?}"),
        }
    }
    found
}

fn assert_reference(obs: AdsbObservation) {
    assert_eq!(obs.downlink_format, 17);
    assert_eq!(obs.capability, 5);
    assert_eq!(obs.icao, 0x0048_40d6);
    assert_eq!(obs.type_code, 4);
    assert_eq!(obs.parity, 0x0057_6098);
    assert_eq!(obs.len, 14);
    assert_eq!(obs.bytes, FRAME);
}

#[test]
fn stored_reference_recording_has_preamble_pulses() {
    let samples = ppm_recording(&FRAME);
    assert_eq!(samples.len(), 240);
    for (i, sample) in samples.iter().take(16).enumerate() {
        let high = matches!(i, 0 | 2 | 7 | 9);
        assert_eq!(*sample >= 0.5, high);
    }
}

#[test]
fn shifted_prefixes_and_trailing_silence_keep_fields() {
    for prefix in 0..=16 {
        let found = drain(&mut AdsbDecoder::new(), &padded(prefix, 16));
        assert_eq!(found.len(), 1, "prefix {prefix}");
        assert_reference(found[0]);
    }
}

#[test]
fn overlapping_windows_emit_one_message() {
    let samples = padded(8, 32);
    let window = 64usize;
    let hop = 32usize;
    assert!(hop < window);
    let mut decoder = AdsbDecoder::new();
    let mut found = Vec::new();
    let mut fed = 0usize;
    let mut start = 0usize;
    let mut previous_end = 0usize;
    while start < samples.len() {
        let end = (start + window).min(samples.len());
        if previous_end > 0 {
            assert!(start < previous_end);
        }
        if end > fed {
            found.extend(drain(&mut decoder, &samples[fed..end]));
            fed = end;
        }
        previous_end = end;
        if end == samples.len() {
            break;
        }
        start += hop;
    }
    assert_eq!(fed, samples.len());
    assert_eq!(found.len(), 1);
    assert_reference(found[0]);
}
