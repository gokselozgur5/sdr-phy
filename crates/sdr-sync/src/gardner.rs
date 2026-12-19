use sdr_dsp::{Iq32, PhyError};

use crate::farrow::CubicFarrow;

/// Streaming symbol timing for complex baseband sampled at two samples per symbol.
#[derive(Clone)]
pub struct GardnerTiming {
    farrow: CubicFarrow,
    next: f64,
    at_center: bool,
}

impl GardnerTiming {
    /// Starts the first symbol at input position `1 + initial_fraction`.
    /// It is emitted when the fourth sample arrives, a delay of
    /// `2 - initial_fraction` input samples relative to the symbol position.
    pub fn new(initial_fraction: f32) -> Result<Self, PhyError> {
        if !(0.0..1.0).contains(&initial_fraction) {
            return Err(PhyError::InvalidParameter("initial_fraction"));
        }
        Ok(Self {
            farrow: CubicFarrow::new(0.0)?,
            next: f64::from(initial_fraction),
            at_center: true,
        })
    }

    /// Consumes one sample and returns a symbol when a center is available.
    pub fn push(&mut self, sample: Iq32) -> Option<Iq32> {
        let window = self.farrow.push_window(sample)?;
        let mut symbol = None;
        while self.next < 1.0 {
            if self.at_center {
                symbol = Some(CubicFarrow::interpolate(window, self.next as f32));
            }
            self.at_center = !self.at_center;
            self.next += 1.0;
        }
        self.next -= 1.0;
        symbol
    }
}
