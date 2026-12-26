use std::collections::VecDeque;

use sdr_dsp::PhyError;

use crate::conv::{check_output_len, TERMINATION_BITS};
use crate::{trellis::soft_pairs, SurvivorRow, ViterbiTrellis};

/// Decodes zero-terminated frames from chunks of soft samples.
///
/// At most `depth` survivor rows are retained. The concatenated output of
/// one frame equals that of [`crate::decode_terminated`] at the same depth.
pub struct StreamingViterbi {
    trellis: ViterbiTrellis,
    rows: VecDeque<SurvivorRow>,
    depth: usize,
}

impl StreamingViterbi {
    /// Creates a decoder with an empty history.
    ///
    /// The depth must cover the six termination bits, so that none of them
    /// can leave the window before the end of the frame is known.
    pub fn new(depth: usize) -> Result<Self, PhyError> {
        if depth < TERMINATION_BITS {
            return Err(PhyError::InvalidParameter("traceback depth"));
        }
        Ok(Self {
            trellis: ViterbiTrellis::new(),
            rows: VecDeque::new(),
            depth,
        })
    }
}
