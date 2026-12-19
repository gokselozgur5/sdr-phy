#![forbid(unsafe_code)]

use std::f64::consts::TAU;

const SEED: u64 = 0x5344_525F_5048_5931;

// SplitMix64 and Box-Muller, independent of the modem and codec.
struct Samples(u64);

impl Samples {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        bits ^ (bits >> 31)
    }

    fn uniform(&mut self) -> f64 {
        ((self.next() >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
    }

    fn normal_pair(&mut self) -> [f64; 2] {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let (sin, cos) = (TAU * self.uniform()).sin_cos();
        [radius * cos, radius * sin]
    }
}

#[test]
fn channel_samples_are_reproducible_and_finite() {
    let mut first = Samples(SEED);
    let mut second = Samples(SEED);
    for _ in 0..32 {
        assert_eq!(first.next(), second.next());
        let uniform = first.uniform();
        assert!((0.0..1.0).contains(&uniform) && uniform > 0.0);
        assert_eq!(uniform, second.uniform());
        let pair = first.normal_pair();
        assert!(pair.into_iter().all(f64::is_finite));
        assert_eq!(pair, second.normal_pair());
    }
}

const PAYLOAD_BYTES: usize = 128;
const PAYLOAD_BITS: usize = 8 * PAYLOAD_BYTES;
const HEADER_BITS: usize = 32;
const FRAME_BYTES: usize = PAYLOAD_BYTES + 8;
const FRAME_BITS: usize = 8 * FRAME_BYTES;
const CODED_BITS: usize = 2 * (FRAME_BITS + 6);

fn byte_bits(byte: u8) -> [u8; 8] {
    std::array::from_fn(|index| (byte >> (7 - index)) & 1)
}

fn encode_payload(payload: &[u8; PAYLOAD_BYTES]) -> Result<[u8; CODED_BITS], sdr_dsp::PhyError> {
    let mut frame = [0; FRAME_BYTES];
    assert_eq!(sdr_fec::encode_frame(payload, &mut frame)?, FRAME_BYTES);

    let mut bits = [0; FRAME_BITS];
    for (output, byte) in bits.as_chunks_mut::<8>().0.iter_mut().zip(frame) {
        output.copy_from_slice(&byte_bits(byte));
    }

    let mut encoder = sdr_fec::ConvolutionalEncoder::new();
    let mut coded = [0; CODED_BITS];
    let (body, tail) = coded.split_at_mut(2 * FRAME_BITS);
    assert_eq!(encoder.encode(&bits, body)?, body.len());
    assert_eq!(encoder.terminate(tail)?, tail.len());
    Ok(coded)
}

#[test]
fn noiseless_frame_recovers_payload_at_the_header_boundary() -> Result<(), sdr_dsp::PhyError> {
    let payload = std::array::from_fn(|index| (index * 29) as u8);
    let soft = encode_payload(&payload)?.map(|bit| if bit == 0 { -32 } else { 32 });
    let mut decoded = [2; FRAME_BITS + 1];

    assert_eq!(
        sdr_fec::decode_terminated(&soft, CODED_BITS / 2, &mut decoded)?,
        FRAME_BITS
    );
    let decisions = &decoded[HEADER_BITS..HEADER_BITS + PAYLOAD_BITS];
    for (actual, byte) in decisions.as_chunks::<8>().0.iter().zip(payload) {
        assert_eq!(actual, &byte_bits(byte));
    }
    assert_eq!(decoded[FRAME_BITS], 2);
    Ok(())
}
