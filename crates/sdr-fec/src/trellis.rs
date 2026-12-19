use sdr_dsp::PhyError;

use crate::conv::generator_bits;

/// Number of states in the constraint-length-seven trellis.
pub const TRELLIS_STATES: usize = 64;

/// A row of predecessor states, indexed by destination state.
/// Unreachable destinations have no predecessor.
pub type SurvivorRow = [Option<u8>; TRELLIS_STATES];

/// Streaming rate-1/2 Viterbi path metrics for generators 171 and 133 (octal).
///
/// State bits hold the last six inputs with the newest bit most significant.
#[derive(Clone, Debug)]
pub struct ViterbiTrellis {
    metrics: [Option<u16>; TRELLIS_STATES],
}

impl Default for ViterbiTrellis {
    fn default() -> Self {
        Self::new()
    }
}

impl ViterbiTrellis {
    /// Starts with zero history as the only reachable state.
    pub fn new() -> Self {
        let mut metrics = [None; TRELLIS_STATES];
        metrics[0] = Some(0);
        Self { metrics }
    }

    /// Returns costs relative to the lowest reachable cost.
    pub fn metrics(&self) -> &[Option<u16>; TRELLIS_STATES] {
        &self.metrics
    }

    /// Advances one step per consecutive pair of soft samples.
    ///
    /// Returns the number of survivor rows written. Errors leave the metrics
    /// and output untouched. Any unused output rows are left untouched.
    pub fn advance(&mut self, soft: &[i8], output: &mut [SurvivorRow]) -> Result<usize, PhyError> {
        let pairs = soft_pairs(soft)?;
        if output.len() < pairs.len() {
            return Err(PhyError::BufferTooSmall {
                required: pairs.len(),
                provided: output.len(),
            });
        }
        for (&pair, row) in pairs.iter().zip(output) {
            *row = self.step(pair);
        }
        Ok(pairs.len())
    }

    /// Advances one input bit from a soft pair in generator order.
    ///
    /// Positive values favor one, negative values favor zero, and zero is
    /// neutral. Equal costs select the smaller predecessor state.
    pub fn step(&mut self, soft: [i8; 2]) -> SurvivorRow {
        let mut costs = [None; TRELLIS_STATES];
        let mut survivors = [None; TRELLIS_STATES];
        for (destination, (cost, survivor)) in costs.iter_mut().zip(&mut survivors).enumerate() {
            let best = (0..=1)
                .filter_map(|oldest| {
                    let predecessor = ((destination & 31) << 1) | oldest;
                    let base = self.metrics[predecessor]?;
                    let register = ((destination << 1) | oldest) as u8;
                    Some((u32::from(base) + branch_cost(register, soft), predecessor))
                })
                .min();
            if let Some((best_cost, predecessor)) = best {
                *cost = Some(best_cost);
                *survivor = Some(predecessor as u8);
            }
        }

        let minimum = costs.iter().flatten().copied().min().unwrap_or(0);
        // Every state can be reached from any state in six steps with
        // at most 256 cost per step. Before six steps, all paths start
        // at zero, so reachable costs also differ by at most 6 * 256.
        self.metrics = costs.map(|cost| cost.map(|cost| (cost - minimum) as u16));
        survivors
    }
}

fn branch_cost(register: u8, soft: [i8; 2]) -> u32 {
    generator_bits(register)
        .into_iter()
        .zip(soft)
        .map(|(bit, sample)| {
            let sample = i32::from(sample);
            (if bit == 0 {
                sample.max(0)
            } else {
                (-sample).max(0)
            }) as u32
        })
        .sum()
}

pub(crate) fn soft_pairs(soft: &[i8]) -> Result<&[[i8; 2]], PhyError> {
    let (pairs, remainder) = soft.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(PhyError::InvalidParameter("soft input length"));
    }
    Ok(pairs)
}
