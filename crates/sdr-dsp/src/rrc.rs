use crate::PhyError;

/// A root-raised-cosine pulse design on a centered sample grid.
#[derive(Clone, Copy, Debug)]
pub struct RrcDesign {
    roll_off: f64,
    samples_per_symbol: usize,
    delay: usize,
}

impl RrcDesign {
    /// Validates a roll-off in [0, 1] and positive sampling rate and span.
    ///
    /// The span is the distance between the first and last tap in symbols.
    /// Its product with the samples per symbol must be even to center a tap.
    pub fn new(roll_off: f64, samples_per_symbol: usize, span: usize) -> Result<Self, PhyError> {
        if !(0.0..=1.0).contains(&roll_off) {
            return Err(PhyError::InvalidParameter("roll_off"));
        }
        if samples_per_symbol == 0 {
            return Err(PhyError::InvalidParameter("samples_per_symbol"));
        }
        let intervals = samples_per_symbol
            .checked_mul(span)
            .filter(|&n| n != 0 && n % 2 == 0)
            .ok_or(PhyError::InvalidParameter("span"))?;
        Ok(Self {
            roll_off,
            samples_per_symbol,
            delay: intervals / 2,
        })
    }

    /// Returns the roll-off and samples per symbol.
    pub fn sampling(&self) -> (f64, usize) {
        (self.roll_off, self.samples_per_symbol)
    }

    /// Returns the number of taps required in the output buffer.
    pub fn tap_count(&self) -> usize {
        2 * self.delay + 1
    }

    /// Returns the group delay of one filter in samples.
    pub fn group_delay(&self) -> usize {
        self.delay
    }
}
