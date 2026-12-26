use sdr_fec::{decode_terminated, ConvolutionalEncoder, StreamingViterbi};

fn frame(payload: &[u8]) -> Vec<i8> {
    let mut encoder = ConvolutionalEncoder::new();
    let mut coded = vec![0; 2 * (payload.len() + 6)];
    let (data, tail) = coded.split_at_mut(2 * payload.len());
    encoder.encode(payload, data).unwrap();
    encoder.terminate(tail).unwrap();
    coded
        .into_iter()
        .map(|bit| if bit == 0 { -100 } else { 100 })
        .collect()
}

fn payload() -> Vec<u8> {
    (0..32)
        .map(|i| u8::from(i % 3 == 0 || i % 7 == 2))
        .collect()
}

/// Decodes the chunks in order and checks the latency after each one.
fn stream(depth: usize, chunks: &[&[i8]]) -> Vec<u8> {
    let mut decoder = StreamingViterbi::new(depth).unwrap();
    let mut output = [2; 64];
    let (mut steps, mut length) = (0, 0);
    for chunk in chunks {
        length += decoder.push(chunk, &mut output[length..]).unwrap();
        steps += chunk.len() / 2;
        assert_eq!(length, steps.saturating_sub(depth));
    }
    length += decoder.flush(&mut output[length..]).unwrap();
    output[..length].to_vec()
}

#[test]
fn every_cut_matches_one_shot_decoding() {
    let noisy: Vec<i8> = (0..76).map(|i| (i * 73 % 251 - 125) as i8).collect();
    for soft in [frame(&payload()), noisy] {
        for depth in [6, 7, 8, 38, usize::MAX] {
            let mut expected = [2; 32];
            assert_eq!(decode_terminated(&soft, depth, &mut expected), Ok(32));
            for cut in (0..=soft.len()).step_by(2) {
                let (head, tail) = soft.split_at(cut);
                assert_eq!(stream(depth, &[head, tail]), expected);
            }
            let pairs: Vec<_> = soft.chunks(2).collect();
            assert_eq!(stream(depth, &pairs), expected);
        }
    }
}
