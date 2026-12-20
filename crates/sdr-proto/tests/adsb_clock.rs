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

#[test]
fn stored_reference_recording_has_preamble_pulses() {
    let samples = ppm_recording(&FRAME);
    assert_eq!(samples.len(), 240);
    for i in 0..16 {
        let high = matches!(i, 0 | 2 | 7 | 9);
        assert_eq!(samples[i] >= 0.5, high);
    }
}
