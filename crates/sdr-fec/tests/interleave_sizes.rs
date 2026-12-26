//! Interleaver orders and burst spreading checked against an independent grid model.

use sdr_fec::{deinterleave, interleave};

const SHAPES: [(usize, usize); 4] = [(2, 5), (3, 2), (5, 3), (4, 7)];

/// Fills a `depth` x `width` grid row by row, then reads it column by column.
fn model(depth: usize, width: usize, len: usize) -> Vec<u8> {
    let labels: Vec<u8> = (0..len).map(|label| label as u8).collect();
    let mut order = Vec::new();
    for block in labels.chunks(depth * width) {
        let mut grid = vec![vec![None; width]; depth];
        for (cell, &label) in grid.iter_mut().flatten().zip(block) {
            *cell = Some(label);
        }
        for column in 0..width {
            order.extend(grid.iter().filter_map(|row| row[column]));
        }
    }
    order
}

/// Output of the crate for the labels `0..len`.
fn mixed(depth: usize, width: usize, len: usize) -> Vec<u8> {
    let labels: Vec<u8> = (0..len).map(|label| label as u8).collect();
    let mut output = vec![0; len];
    assert_eq!(interleave(depth, width, &labels, &mut output), Ok(len));
    output
}

#[test]
fn matches_the_grid_model_at_every_length() {
    let ragged = [0, 5, 10, 1, 6, 11, 2, 7, 12, 3, 8, 4, 9];
    assert_eq!(mixed(3, 5, 13), ragged);
    assert_eq!(mixed(3, 2, 6), [0, 2, 4, 1, 3, 5]);
    for (depth, width) in SHAPES.into_iter().chain([(3, 5)]) {
        for len in 0..=2 * depth * width + 1 {
            let expected = model(depth, width, len);
            assert_eq!(
                mixed(depth, width, len),
                expected,
                "{depth}x{width} len {len}"
            );
        }
    }
}

/// Most labels of one row (outer word) inside a burst of one block.
fn worst_row(burst: &[u8], width: usize) -> usize {
    let row = |label: u8| usize::from(label) / width;
    let hits = |&label: &u8| {
        burst
            .iter()
            .filter(|&&other| row(other) == row(label))
            .count()
    };
    burst.iter().map(hits).max().unwrap_or(0)
}

#[test]
fn full_blocks_spread_bursts_across_rows() {
    for (depth, width) in SHAPES {
        let cells = depth * width;
        let (output, identity) = (mixed(depth, width, cells), model(1, cells, cells));
        for len in 1..=cells {
            for (start, burst) in output.windows(len).enumerate() {
                let hits = worst_row(burst, width);
                assert!(hits <= len.div_ceil(depth), "{depth}x{width} {start}+{len}");
            }
            let unmixed = identity.windows(len).map(|burst| worst_row(burst, width));
            assert_eq!(unmixed.max(), Some(len.min(width)));
        }
    }
}

#[test]
fn ragged_blocks_match_the_model_burst_concentration() {
    // Positions 9..12 hold labels 3, 8, 4 from rows 0, 1, 0: above ceil(3 / 3).
    assert_eq!(worst_row(&mixed(3, 5, 13)[9..12], 5), 2);
    for (depth, width) in SHAPES.into_iter().chain([(3, 5)]) {
        for cells in 1..depth * width {
            let (output, expected) = (mixed(depth, width, cells), model(depth, width, cells));
            for len in 1..=cells {
                let worst = |order: &[u8]| {
                    let hits = order.windows(len).map(|burst| worst_row(burst, width));
                    hits.max()
                };
                let context = format!("{depth}x{width} len {cells} burst {len}");
                assert_eq!(worst(&output), worst(&expected), "{context}");
            }
        }
    }
}

#[test]
fn deinterleave_restores_every_length() {
    for (depth, width) in SHAPES.into_iter().chain([(3, 5)]) {
        for len in 0..=2 * depth * width + 1 {
            let mut restored = vec![0; len];
            let input = mixed(depth, width, len);
            let result = deinterleave(depth, width, &input, &mut restored);
            assert_eq!(result, Ok(len));
            let labels: Vec<u8> = (0..len).map(|label| label as u8).collect();
            assert_eq!(restored, labels, "{depth}x{width} len {len}");
        }
    }
}
