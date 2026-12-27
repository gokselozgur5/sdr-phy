//! Public codec contracts for reset and caller-provided output buffers.

use sdr_dsp::PhyError;
use sdr_fec::ConvolutionalEncoder;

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
