use sdr_fec::{decode_terminated, ConvolutionalEncoder};

fn soft_sample(bit: u8) -> i8 {
    if bit == 0 {
        i8::MIN
    } else {
        i8::MAX
    }
}

#[test]
fn round_trips_terminated_blocks_at_multiple_depths() {
    for payload in [&[1][..], &[1, 0, 1, 1, 0, 1, 0, 0, 1], &[1; 129]] {
        let mut encoder = ConvolutionalEncoder::new();
        let mut coded = vec![0; 2 * (payload.len() + 6)];
        let (data, tail) = coded.split_at_mut(2 * payload.len());
        encoder.encode(payload, data).unwrap();
        encoder.terminate(tail).unwrap();
        let soft: Vec<_> = coded.into_iter().map(soft_sample).collect();

        for depth in [1, 6, 7, 16, 35, usize::MAX] {
            let mut output = vec![2; payload.len() + 1];
            assert_eq!(
                decode_terminated(&soft, depth, &mut output),
                Ok(payload.len())
            );
            assert_eq!(&output[..payload.len()], payload);
            assert_eq!(output[payload.len()], 2);
        }
    }
}

#[test]
fn decodes_an_independent_vector_with_erased_payload_samples() {
    // Generator-order pairs for payload 0110 followed by six zero inputs.
    let coded = [0, 0, 1, 1, 0, 1, 0, 1, 0, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 0];
    let mut soft = coded.map(soft_sample);
    soft[..8].fill(0);
    for depth in [7, 10, 64] {
        let mut output = [2; 4];
        assert_eq!(decode_terminated(&soft, depth, &mut output), Ok(4));
        assert_eq!(output, [0, 1, 1, 0]);
    }
}
