use sdr_dsp::PhyError;
use sdr_fec::ConvolutionalEncoder;

#[test]
fn impulse_matches_generator_taps_and_zero_tail_clears_history() {
    let mut encoder = ConvolutionalEncoder::new();
    let mut encoded = [2; 15];

    assert_eq!(encoder.encode(&[1], &mut encoded[..2]), Ok(2));
    assert_eq!(encoder.terminate(&mut encoded[2..]), Ok(12));

    // Read the seven coefficients from most to least significant, starting
    // at delay zero. Octal 171 taps delays 0, 1, 2, 3, 6 and octal 133 taps
    // delays 0, 2, 3, 5, 6. The impulse yields 11 10 11 11 00 01 11.
    assert_eq!(encoded, [1, 1, 1, 0, 1, 1, 1, 1, 0, 0, 0, 1, 1, 1, 2]);

    let mut next = [2; 2];
    assert_eq!(encoder.encode(&[0], &mut next), Ok(2));
    assert_eq!(next, [0, 0]);
}

#[test]
fn split_encoding_matches_one_call_at_every_boundary() {
    let payload = [1, 0, 1, 1, 0, 0, 1, 0];
    // XOR the documented delays for each payload bit and six trailing zeros.
    // Payload pairs: 11 10 00 10 01 01 11 11. Tail pairs: 01 00 00 01 11 00.
    let expected = [1, 1, 1, 0, 0, 0, 1, 0, 0, 1, 0, 1, 1, 1, 1, 1];
    let expected_tail = [0, 1, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0];
    let mut one_call = [2; 16];
    assert_eq!(
        ConvolutionalEncoder::new().encode(&payload, &mut one_call),
        Ok(expected.len())
    );
    assert_eq!(one_call, expected);

    for split in 0..=payload.len() {
        let mut encoder = ConvolutionalEncoder::new();
        for _ in 0..2 {
            let mut actual = [2; 16];
            let (first, second) = actual.split_at_mut(2 * split);
            assert_eq!(encoder.encode(&payload[..split], first), Ok(first.len()));
            assert_eq!(encoder.encode(&payload[split..], second), Ok(second.len()));
            assert_eq!(actual, expected);

            let mut tail = [2; 13];
            assert_eq!(encoder.terminate(&mut tail), Ok(12));
            assert_eq!(tail[..12], expected_tail);
            assert_eq!(tail[12], 2);
        }
    }
}

#[test]
fn reset_discards_all_six_history_bits() {
    let mut encoder = ConvolutionalEncoder::new();
    assert_eq!(encoder.encode(&[1; 6], &mut [0; 12]), Ok(12));
    encoder.reset();

    let mut encoded = [2; 12];
    assert_eq!(encoder.encode(&[0; 6], &mut encoded), Ok(12));
    assert_eq!(encoded, [0; 12]);
}

#[test]
fn rejected_calls_preserve_history_and_output() {
    let mut encoder = ConvolutionalEncoder::new();
    for (input, capacity, error) in [
        (&[0, 2][..], 4, PhyError::InvalidParameter("input bit")),
        (
            &[0, 1][..],
            3,
            PhyError::BufferTooSmall {
                required: 4,
                provided: 3,
            },
        ),
    ] {
        encoder.reset();
        assert_eq!(encoder.encode(&[1], &mut [0; 2]), Ok(2));
        let mut output = [2; 4];
        assert_eq!(encoder.encode(input, &mut output[..capacity]), Err(error));
        assert_eq!(output, [2; 4]);

        let mut tail = [2; 12];
        assert_eq!(encoder.terminate(&mut tail), Ok(12));
        assert_eq!(tail, [1, 0, 1, 1, 1, 1, 0, 0, 0, 1, 1, 1]);
    }
}

#[test]
fn short_termination_can_be_retried() {
    let mut encoder = ConvolutionalEncoder::new();
    assert_eq!(encoder.encode(&[1], &mut [0; 2]), Ok(2));

    let mut tail = [2; 12];
    assert_eq!(
        encoder.terminate(&mut tail[..11]),
        Err(PhyError::BufferTooSmall {
            required: 12,
            provided: 11
        })
    );
    assert_eq!(tail, [2; 12]);
    assert_eq!(encoder.terminate(&mut tail), Ok(12));
    assert_eq!(tail, [1, 0, 1, 1, 1, 1, 0, 0, 0, 1, 1, 1]);
}
