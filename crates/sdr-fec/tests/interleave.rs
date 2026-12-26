use sdr_dsp::PhyError;
use sdr_fec::{deinterleave, encode_rs, interleave, rs_correct, RS_K, RS_N};

const LEN: usize = 2 * RS_N;

#[test]
fn writes_rows_and_reads_columns() {
    let mut output = [0; 6];
    assert_eq!(interleave(2, 3, &[0, 1, 2, 3, 4, 5], &mut output), Ok(6));
    assert_eq!(output, [0, 3, 1, 4, 2, 5]);
}

#[test]
fn skips_missing_cells_of_a_partial_block() {
    let mut output = [9; 6];
    assert_eq!(interleave(2, 3, &[0, 1, 2, 3, 4], &mut output), Ok(5));
    assert_eq!(output, [0, 3, 1, 4, 2, 9]);
}

#[test]
fn separates_adjacent_positions_into_different_rows() {
    let mut output = [0; 6];
    interleave(2, 3, &[0, 1, 2, 3, 4, 5], &mut output).unwrap();
    assert!(output.windows(2).all(|pair| pair[0] / 3 != pair[1] / 3));
}

#[test]
fn rejects_bad_requests_without_writing() {
    let mut output = [9; 2];
    let short = PhyError::BufferTooSmall {
        required: 3,
        provided: 2,
    };
    assert_eq!(interleave(2, 3, &[0, 1, 2], &mut output), Err(short));
    for (depth, width) in [(0, 3), (2, 0)] {
        let result = interleave(depth, width, &[0], &mut output);
        assert!(matches!(result, Err(PhyError::InvalidParameter(_))));
    }
    assert_eq!(output, [9; 2]);
}

#[test]
fn recovers_the_source_after_full_and_partial_blocks() {
    let source: [u8; 17] = core::array::from_fn(|index| index as u8);
    for len in 0..=source.len() {
        let (mut mixed, mut restored) = ([0; 17], [0; 17]);
        interleave(2, 3, &source[..len], &mut mixed).unwrap();
        let mut seen = mixed[..len].to_vec();
        seen.sort_unstable();
        assert_eq!(seen, source[..len]);
        assert_eq!(deinterleave(2, 3, &mixed[..len], &mut restored), Ok(len));
        assert_eq!(restored[..len], source[..len]);
    }
}

#[test]
fn deinterleave_rejects_bad_requests_without_writing() {
    let mut output = [9; 2];
    let result = deinterleave(2, 3, &[0, 1, 2], &mut output);
    assert!(matches!(result, Err(PhyError::BufferTooSmall { .. })));
    for (depth, width) in [(0, 3), (2, 0)] {
        let result = deinterleave(depth, width, &[0], &mut output);
        assert!(matches!(result, Err(PhyError::InvalidParameter(_))));
    }
    assert_eq!(output, [9; 2]);
}

#[test]
fn spreads_a_burst_so_both_outer_words_recover() {
    let mut words = [0; LEN];
    for (row, word) in words.chunks_mut(RS_N).enumerate() {
        let info: [u8; RS_K] = core::array::from_fn(|index| (index * 7 + row * 31) as u8);
        encode_rs(&info, word).unwrap();
    }
    let mut sent = [0; LEN];
    interleave(2, RS_N, &words, &mut sent).unwrap();
    for start in [0, 1, 239, LEN - 32] {
        let mut received = sent;
        received[start..start + 32]
            .iter_mut()
            .for_each(|byte| *byte ^= 0x5A);
        let mut restored = [0; LEN];
        deinterleave(2, RS_N, &received, &mut restored).unwrap();
        for word in restored.chunks_mut(RS_N) {
            assert_eq!(rs_correct(word), Ok(16));
        }
        assert_eq!(restored, words);
    }
    words[..32].iter_mut().for_each(|byte| *byte ^= 0x5A);
    assert!(rs_correct(&mut words[..RS_N]).is_err());
}
