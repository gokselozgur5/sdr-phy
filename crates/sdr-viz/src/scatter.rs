use std::collections::VecDeque;

use sdr_dsp::{Iq32, PhyError};

/// Keeps the most recent finite samples of a constellation, oldest first.
pub struct ConstellationHistory {
    capacity: usize,
    points: VecDeque<Iq32>,
}

impl ConstellationHistory {
    /// Allocates room for a positive number of points, once.
    pub fn new(capacity: usize) -> Result<Self, PhyError> {
        let mut points = VecDeque::new();
        if capacity == 0 || points.try_reserve_exact(capacity).is_err() {
            return Err(PhyError::InvalidParameter("capacity"));
        }
        Ok(Self { capacity, points })
    }

    /// The number of points the history can hold.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Appends samples in order, evicting the oldest points when full.
    /// Samples with a NaN or infinite component are ignored.
    pub fn push(&mut self, samples: &[Iq32]) {
        let finite = samples
            .iter()
            .filter(|sample| sample.re.is_finite() && sample.im.is_finite());
        for &sample in finite {
            if self.points.len() == self.capacity {
                self.points.pop_front();
            }
            self.points.push_back(sample);
        }
    }

    /// Returns the held points from oldest to newest, unscaled.
    pub fn points(&self) -> impl ExactSizeIterator<Item = Iq32> + '_ {
        self.points.iter().copied()
    }

    /// Discards all points and keeps the storage.
    pub fn reset(&mut self) {
        self.points.clear();
    }
}
