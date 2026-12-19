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
}
