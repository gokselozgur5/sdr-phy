/// Accumulates complex sample power with a scaled running sum.
#[derive(Clone, Debug, Default)]
pub struct PowerSum {
    scale: f64,
    sumsq: f64,
    len: usize,
}

impl PowerSum {
    /// Starts with an empty accumulator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of accepted samples.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns true when no sample has been accepted.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Clears the scaled sum and the accepted count.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns the accumulated sum of squared magnitudes.
    pub fn total(&self) -> f64 {
        if self.scale == 0.0 {
            0.0
        } else {
            self.scale * self.scale * self.sumsq
        }
    }
}
