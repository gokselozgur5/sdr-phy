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

    /// Accepts whole soft pairs and writes the bits whose rows leave the window.
    ///
    /// After `n` pairs in a frame, `max(0, n - depth)` bits have been written.
    /// Returns the number written by this call; output bytes after that length
    /// are untouched. Errors leave the history and output untouched.
    pub fn push(&mut self, soft: &[i8], output: &mut [u8]) -> Result<usize, PhyError> {
        let pairs = soft_pairs(soft)?;
        let room = self.depth - self.rows.len();
        let required = pairs.len().saturating_sub(room);
        check_output_len(required, output.len())?;
        self.rows
            .try_reserve(pairs.len().min(room))
            .map_err(|_| PhyError::InvalidParameter("traceback storage"))?;
        let mut output = output.iter_mut();
        for &pair in pairs {
            if self.rows.len() == self.depth {
                self.rows.pop_front();
                if let Some(bit) = output.next() {
                    *bit = self.oldest_bit();
                }
            }
            self.rows.push_back(self.trellis.step(pair));
        }
        Ok(required)
    }

    // Traces from the lowest-cost current state, smaller state on ties.
    fn oldest_bit(&self) -> u8 {
        let metrics = self.trellis.metrics();
        let mut state = metrics.iter().position(|&cost| cost == Some(0)).unwrap();
        for row in self.rows.iter().rev() {
            state = usize::from(row[state].unwrap());
        }
        (state >> 5) as u8
    }

    /// Ends the frame by tracing the undecided bits from state zero.
    ///
    /// Returns the number of bits written, omitting the six termination bits,
    /// and clears the history for the next frame. Output bytes after the
    /// returned length are untouched. A frame shorter than six pairs or a
    /// short buffer is an error that leaves the history and output untouched.
    pub fn flush(&mut self, output: &mut [u8]) -> Result<usize, PhyError> {
        let pending = self
            .rows
            .len()
            .checked_sub(TERMINATION_BITS)
            .ok_or(PhyError::InvalidParameter("terminated frame length"))?;
        check_output_len(pending, output.len())?;
        let mut state = 0;
        for (index, row) in self.rows.iter().enumerate().rev() {
            if let Some(bit) = output[..pending].get_mut(index) {
                *bit = (state >> 5) as u8;
            }
            state = usize::from(row[state].unwrap());
        }
        self.rows.clear();
        self.trellis = ViterbiTrellis::new();
        Ok(pending)
    }
}
