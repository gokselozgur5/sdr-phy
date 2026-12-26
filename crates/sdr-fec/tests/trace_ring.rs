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

#[test]
fn short_ring_matches_full_history_on_a_noiseless_frame() {
    let soft = frame(&payload());
    let mut full = [2; 32];
    assert_eq!(decode_terminated(&soft, usize::MAX, &mut full), Ok(32));
    let chunks: Vec<_> = soft.chunks(10).collect();
    assert_eq!(stream(8, &chunks), full);
    assert_eq!(full[..], payload());
}

#[test]
fn errors_preserve_output_and_history() {
    use sdr_dsp::PhyError;

    let depth_error = PhyError::InvalidParameter("traceback depth");
    assert_eq!(StreamingViterbi::new(5).err(), Some(depth_error));

    let soft = frame(&payload());
    let mut decoder = StreamingViterbi::new(8).unwrap();
    let mut output = [2; 32];
    let short = Err(PhyError::InvalidParameter("terminated frame length"));
    assert_eq!(decoder.flush(&mut output), short);
    let odd = Err(PhyError::InvalidParameter("soft input length"));
    assert_eq!(decoder.push(&soft[..3], &mut output), odd);
    let small = |required, provided| Err(PhyError::BufferTooSmall { required, provided });
    assert_eq!(decoder.push(&soft, &mut output[..29]), small(30, 29));
    assert_eq!(output, [2; 32]);

    assert_eq!(decoder.push(&soft, &mut output), Ok(30));
    assert_eq!(decoder.flush(&mut output[30..31]), small(2, 1));
    assert_eq!(output[30..], [2; 2]);
    assert_eq!(decoder.flush(&mut output[30..]), Ok(2));
    assert_eq!(output[..], payload());

    // A flushed decoder starts the next frame from state zero.
    assert_eq!(decoder.push(&soft, &mut output), Ok(30));
    assert_eq!(decoder.flush(&mut output[30..]), Ok(2));
    assert_eq!(output[..], payload());
}

#[test]
fn ties_reset_and_unused_output_match_one_shot_decoding() {
    let noisy: Vec<i8> = (0..76).map(|i| (i * 73 % 251 - 125) as i8).collect();
    let mut decoder = StreamingViterbi::new(6).unwrap();
    // Zero samples tie every state, then leave every state at zero cost.
    // Only a six-row window exposes the tie: older bits all trace to zero.
    for soft in [vec![0; 76], noisy] {
        let mut expected = [2; 40];
        assert_eq!(decode_terminated(&soft, 6, &mut expected), Ok(32));
        let mut output = [2; 40];
        assert_eq!(decoder.push(&soft, &mut output), Ok(32));
        assert_eq!(decoder.flush(&mut output[32..]), Ok(0));
        assert_eq!(output, expected);
    }
}
