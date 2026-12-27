//! Public codec contracts for reset and caller-provided output buffers.

use sdr_dsp::PhyError;
use sdr_fec::{decode_terminated, encode_rs, ConvolutionalEncoder};

/// Coded pair for a lone one bit: each generator contributes its delay-zero tap.
fn first_pair() -> [u8; 2] {
    [0o171u8, 0o133].map(|generator| (generator >> 6) & 1)
}

fn short(required: usize, provided: usize) -> Result<usize, PhyError> {
    Err(PhyError::BufferTooSmall { required, provided })
}

#[test]
fn convolutional_short_output_consumes_nothing() {
    let mut encoder = ConvolutionalEncoder::new();
    let mut small = [0xAA; 1];
    assert_eq!(encoder.encode(&[1], &mut small), short(2, 1));
    assert_eq!(small, [0xAA]);

    let mut retried = [0xAA; 2];
    assert_eq!(encoder.encode(&[1], &mut retried), Ok(2));
    let mut fresh = [0xAA; 2];
    assert_eq!(ConvolutionalEncoder::new().encode(&[1], &mut fresh), Ok(2));
    assert_eq!(retried, fresh);
    assert_eq!(retried, first_pair());
}

#[test]
fn convolutional_oversized_output_and_reset() {
    let mut encoder = ConvolutionalEncoder::new();
    let mut wide = [0xAA; 4];
    assert_eq!(encoder.encode(&[1], &mut wide), Ok(2));
    assert_eq!(wide[..2], first_pair());
    assert_eq!(wide[2..], [0xAA; 2]);

    encoder.reset();
    let mut again = [0xAA; 2];
    assert_eq!(encoder.encode(&[1], &mut again), Ok(2));
    assert_eq!(again, first_pair());
}

/// Multiplication in GF(256) reduced by x^8 + x^7 + x^2 + x + 1.
fn mul(a: u8, b: u8) -> u8 {
    (0..8).rev().fold(0, |product, bit| {
        let carry = if product & 0x80 != 0 { 0x87 } else { 0 };
        (product << 1) ^ carry ^ if (b >> bit) & 1 != 0 { a } else { 0 }
    })
}

/// Remainder of info(x) * x^32 divided by the product of (x - alpha^(11 j)).
fn reference_parity(info: &[u8]) -> Vec<u8> {
    let mut generator = vec![1u8];
    for j in 112..144 {
        let root = (0..11 * j % 255).fold(1, |power, _| mul(power, 2));
        generator.push(0);
        for i in (1..generator.len()).rev() {
            generator[i] ^= mul(generator[i - 1], root);
        }
    }
    let mut dividend = [info, &[0; 32]].concat();
    for i in 0..info.len() {
        let factor = dividend[i];
        for (slot, &coefficient) in dividend[i..].iter_mut().zip(&generator) {
            *slot ^= mul(factor, coefficient);
        }
    }
    dividend.split_off(info.len())
}

#[test]
fn reed_solomon_short_and_oversized_outputs() {
    let info: [u8; 223] = std::array::from_fn(|i| (i * 7 + 1) as u8);
    let parity = reference_parity(&info);

    let mut small = [0xAA; 254];
    assert_eq!(encode_rs(&info, &mut small), short(255, 254));
    assert_eq!(small, [0xAA; 254]);

    for length in [255, 256] {
        let mut output = vec![0xAA; length];
        assert_eq!(encode_rs(&info, &mut output), Ok(255));
        assert_eq!(output[..223], info);
        assert_eq!(output[223..255], parity[..]);
        assert!(output[255..].iter().all(|&byte| byte == 0xAA));
    }
}

/// Zero-terminated frame for one payload bit: the generator taps, delay by delay.
fn one_bit_frame() -> [i8; 14] {
    std::array::from_fn(|i| {
        let generator = [0o171u8, 0o133][i % 2];
        if (generator >> (6 - i / 2)) & 1 == 1 {
            i8::MAX
        } else {
            i8::MIN
        }
    })
}

#[test]
fn soft_decode_respects_output_bounds_between_calls() {
    let frame = one_bit_frame();
    assert_eq!(decode_terminated(&frame, 7, &mut []), short(1, 0));

    for length in [1, 4, 1] {
        let mut output = vec![0xAA; length];
        assert_eq!(decode_terminated(&frame, 7, &mut output), Ok(1));
        assert_eq!(output[0], 1);
        assert!(output[1..].iter().all(|&byte| byte == 0xAA));
    }
}
