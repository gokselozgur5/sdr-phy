use std::collections::VecDeque;

use sdr_dsp::PhyError;

use crate::conv::{check_output_len, TERMINATION_BITS};
use crate::{trellis::soft_pairs, SurvivorRow, ViterbiTrellis};

/// Decodes one zero-terminated frame and returns the payload length in bits.
///
/// Input is in generator order, with positive samples favoring one. The six
/// termination bits are omitted and any unused output bytes are untouched.
/// Errors leave output untouched. Each call starts with an empty history.
///
/// The positive depth limits the number of survivor rows retained. When a
/// row leaves the window, its bit is decided from the lowest-cost current
/// state, preferring the smaller state on ties. The remaining rows are
/// traced from state zero. A depth covering the frame gives full-frame
/// terminated traceback.
pub fn decode_terminated(soft: &[i8], depth: usize, output: &mut [u8]) -> Result<usize, PhyError> {
    let pairs = soft_pairs(soft)?;
    if pairs.len() < TERMINATION_BITS {
        return Err(PhyError::InvalidParameter("terminated frame length"));
    }
    let payload = pairs.len() - TERMINATION_BITS;
    if depth == 0 {
        return Err(PhyError::InvalidParameter("traceback depth"));
    }
    check_output_len(payload, output.len())?;
    let depth = depth.min(pairs.len());
    let mut rows = VecDeque::<SurvivorRow>::new();
    rows.try_reserve_exact(depth)
        .map_err(|_| PhyError::InvalidParameter("traceback storage"))?;
    let mut trellis = ViterbiTrellis::new();
    let output = &mut output[..payload];
    for (index, &pair) in pairs.iter().enumerate() {
        if rows.len() == depth {
            rows.pop_front();
            if let Some(bit) = output.get_mut(index - depth) {
                let metrics = trellis.metrics();
                let mut state = metrics.iter().position(|&cost| cost == Some(0)).unwrap();
                for row in rows.iter().rev() {
                    state = usize::from(row[state].unwrap());
                }
                *bit = (state >> 5) as u8;
            }
        }
        rows.push_back(trellis.step(pair));
    }
    // Six tail steps make state zero reachable. Every selected survivor
    // leads to a reachable predecessor, including before the trellis fills.
    let mut state = 0;
    for (index, row) in (0..pairs.len()).rev().zip(rows.iter().rev()) {
        if let Some(bit) = output.get_mut(index) {
            *bit = (state >> 5) as u8;
        }
        state = usize::from(row[state].unwrap());
    }
    Ok(payload)
}
