use sdr_fec::{decode_terminated, ConvolutionalEncoder, ViterbiTrellis};

/// Costs of the zero and one successors of state zero after one pair.
fn successors(soft: [i8; 2]) -> [Option<u16>; 2] {
    let mut trellis = ViterbiTrellis::new();
    trellis.step(soft);
    // The newest of six state bits is the most significant one.
    [trellis.metrics()[0], trellis.metrics()[1 << 5]]
}

#[test]
fn erased_samples_prefer_neither_hypothesis() {
    assert_eq!(successors([0, 0]), [Some(0), Some(0)]);
    assert_eq!(successors([0, 127]), [Some(127), Some(0)]);
    assert_eq!(successors([0, -127]), [Some(0), Some(127)]);
}

fn encode(message: u8) -> [u8; 20] {
    let bits = [3, 2, 1, 0].map(|shift| (message >> shift) & 1);
    let mut coded = [0; 20];
    let mut encoder = ConvolutionalEncoder::new();
    let (data, tail) = coded.split_at_mut(8);
    encoder.encode(&bits, data).unwrap();
    encoder.terminate(tail).unwrap();
    coded
}

#[test]
fn single_erasure_matches_exhaustive_search() {
    let words: [[u8; 20]; 16] = std::array::from_fn(|message| encode(message as u8));
    for (message, sent) in words.iter().enumerate() {
        for position in 0..sent.len() {
            let mut soft = sent.map(|bit| if bit == 0 { -127i8 } else { 127 });
            soft[position] = 0;
            // The erased sample is left out of every candidate's cost.
            let costs = words.map(|word| {
                (0..word.len())
                    .filter(|&i| i != position && (word[i] == 1) != (soft[i] > 0))
                    .map(|i| u32::from(soft[i].unsigned_abs()))
                    .sum::<u32>()
            });
            let best = (0..costs.len()).min_by_key(|&i| costs[i]).unwrap();
            let ties = costs.iter().filter(|&&cost| cost == costs[best]).count();
            assert_eq!(ties, 1, "tie at {:?}", (message, position));

            let mut output = [2; 4];
            assert_eq!(decode_terminated(&soft, 10, &mut output), Ok(4));
            let decoded = output.iter().fold(0, |word, &bit| word << 1 | bit);
            assert_eq!(usize::from(decoded), best, "{:?}", (message, position));
        }
    }
}
