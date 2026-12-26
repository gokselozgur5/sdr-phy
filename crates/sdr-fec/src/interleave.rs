use sdr_dsp::PhyError;

use crate::conv::check_output_len;

/// Permutes `input` with a block interleaver of `depth` rows and `width` columns.
///
/// Each block of `depth * width` bytes is written row by row and read column by
/// column. A shorter final block skips its missing cells, so no padding is
/// emitted. Returns `input.len()`; errors leave `output` untouched.
pub fn interleave(
    depth: usize,
    width: usize,
    input: &[u8],
    output: &mut [u8],
) -> Result<usize, PhyError> {
    check_request(depth, width, input.len(), output.len())?;
    let block = depth.saturating_mul(width);
    for (source, target) in input.chunks(block).zip(output.chunks_mut(block)) {
        for (slot, index) in target.iter_mut().zip(column_order(width, source.len())) {
            *slot = source[index];
        }
    }
    Ok(input.len())
}

/// Reverses [`interleave`] for the same `depth`, `width` and input length.
///
/// Returns `input.len()`; errors leave `output` untouched.
pub fn deinterleave(
    depth: usize,
    width: usize,
    input: &[u8],
    output: &mut [u8],
) -> Result<usize, PhyError> {
    check_request(depth, width, input.len(), output.len())?;
    let block = depth.saturating_mul(width);
    for (source, target) in input.chunks(block).zip(output.chunks_mut(block)) {
        for (&byte, index) in source.iter().zip(column_order(width, source.len())) {
            target[index] = byte;
        }
    }
    Ok(input.len())
}

fn check_request(depth: usize, width: usize, len: usize, out: usize) -> Result<(), PhyError> {
    if depth == 0 || width == 0 {
        return Err(PhyError::InvalidParameter("interleaver shape"));
    }
    check_output_len(len, out)
}

/// Row-major indices of a block of `len` cells, listed column by column.
fn column_order(width: usize, len: usize) -> impl Iterator<Item = usize> {
    (0..width.min(len)).flat_map(move |column| (column..len).step_by(width))
}
