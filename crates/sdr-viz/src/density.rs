use std::collections::VecDeque;

use sdr_dsp::PhyError;

/// Counts the most recent finite constellation points on a square grid.
pub struct ConstellationDensity {
    side: usize,
    extent: f32,
    window: usize,
    counts: Vec<u32>,
    // Oldest first; `None` marks an out-of-view point.
    ring: VecDeque<Option<usize>>,
    outside: usize,
}

impl ConstellationDensity {
    /// Covers `-extent..extent` on both axes with `side * side` bins and
    /// allocates room for a positive number of points, once.
    pub fn new(side: usize, extent: f32, window: usize) -> Result<Self, PhyError> {
        if !extent.is_finite() || extent <= 0.0 {
            return Err(PhyError::InvalidParameter("extent"));
        }
        let mut counts = Vec::new();
        let bins = side.checked_mul(side).filter(|&bins| bins > 0);
        let Some(bins) = bins.filter(|&bins| counts.try_reserve_exact(bins).is_ok()) else {
            return Err(PhyError::InvalidParameter("side"));
        };
        let mut ring = VecDeque::new();
        if window == 0 || ring.try_reserve_exact(window).is_err() {
            return Err(PhyError::InvalidParameter("window"));
        }
        counts.resize(bins, 0);
        Ok(Self {
            side,
            extent,
            window,
            counts,
            ring,
            outside: 0,
        })
    }

    /// Returns row-major counts: rows follow `im`, columns follow `re`.
    pub fn counts(&self) -> &[u32] {
        &self.counts
    }

    /// Returns how many points in the window are out of view.
    pub fn outside(&self) -> usize {
        self.outside
    }

    /// Discards all points and keeps the storage.
    pub fn reset(&mut self) {
        self.counts.fill(0);
        self.ring.clear();
        self.outside = 0;
    }
}
