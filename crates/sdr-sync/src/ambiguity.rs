//! Residual PSK quarter-turn resolution from known reference symbols.

use sdr_dsp::{Iq32, PhyError};

/// Holds the number of counterclockwise quarter-turns found in received symbols.
#[derive(Clone, Copy, Debug)]
pub struct QuarterTurnResolver {
    margin: f64,
    turns: u8,
}

impl QuarterTurnResolver {
    /// Starts with a decision of zero quarter-turns.
    pub fn new(margin: f64) -> Result<Self, PhyError> {
        Ok(Self { margin, turns: 0 })
    }

    /// Returns the held decision.
    pub fn turns(&self) -> u8 {
        self.turns
    }

    /// Rotates one symbol clockwise by the held decision.
    pub fn correct(&self, symbol: Iq32) -> Iq32 {
        let Iq32 { re, im } = symbol;
        let (re, im) = match self.turns {
            1 => (im, -re),
            2 => (-re, -im),
            3 => (-im, re),
            _ => (re, im),
        };
        Iq32 { re, im }
    }
}
