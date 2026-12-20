use crate::{Iq32, PhyError};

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

    /// Adds samples until the slice ends or a component is nonfinite.
    ///
    /// A rejected sample leaves the accepted prefix unchanged.
    pub fn accumulate(&mut self, samples: &[Iq32]) -> Result<(), PhyError> {
        for &sample in samples {
            self.add_sample(sample)?;
        }
        Ok(())
    }

    fn add_sample(&mut self, sample: Iq32) -> Result<(), PhyError> {
        let re = f64::from(sample.re);
        let im = f64::from(sample.im);
        if !re.is_finite() || !im.is_finite() {
            return Err(PhyError::InvalidParameter("sample"));
        }
        let power = re * re + im * im;
        self.len += 1;
        if power == 0.0 {
            return Ok(());
        }
        let magnitude = power.sqrt();
        if self.scale < magnitude {
            let ratio = if self.scale == 0.0 {
                0.0
            } else {
                self.scale / magnitude
            };
            self.sumsq = 1.0 + self.sumsq * ratio * ratio;
            self.scale = magnitude;
        } else {
            let ratio = magnitude / self.scale;
            self.sumsq += ratio * ratio;
        }
        Ok(())
    }
}
