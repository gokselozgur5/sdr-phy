use sdr_dsp::PhyError;
use sdr_fec::interleave;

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
