use sdr_proto::{decode_frame, AdsbDecoder, AdsbObservation};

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
