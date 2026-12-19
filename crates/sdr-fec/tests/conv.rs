use sdr_fec::ConvolutionalEncoder;

#[test]
fn impulse_matches_generator_taps_and_zero_tail_clears_history() {
    let mut encoder = ConvolutionalEncoder::new();
    let mut encoded = [2; 15];

    assert_eq!(encoder.encode(&[1], &mut encoded[..2]), Ok(2));
    assert_eq!(encoder.terminate(&mut encoded[2..]), Ok(12));

    // The impulse visits delays zero through six in order.
    assert_eq!(encoded, [1, 1, 0, 1, 0, 0, 1, 1, 1, 1, 1, 0, 1, 1, 2]);

    let mut next = [2; 2];
    assert_eq!(encoder.encode(&[0], &mut next), Ok(2));
    assert_eq!(next, [0, 0]);
}

#[test]
fn split_encoding_matches_one_call_at_every_boundary() {
    let payload = [1, 0, 1, 1, 0, 0, 1, 0];
    let mut expected = [2; 16];
    assert_eq!(
        ConvolutionalEncoder::new().encode(&payload, &mut expected),
        Ok(expected.len())
    );

    for split in 0..=payload.len() {
        let mut encoder = ConvolutionalEncoder::new();
        let mut actual = [2; 16];
        let (first, second) = actual.split_at_mut(2 * split);
        assert_eq!(encoder.encode(&payload[..split], first), Ok(first.len()));
        assert_eq!(encoder.encode(&payload[split..], second), Ok(second.len()));
        assert_eq!(actual, expected);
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
