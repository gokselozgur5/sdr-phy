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

    /// Correlates aligned symbols with the reference and returns the rotation
    /// of `received` in counterclockwise quarter-turns, from 0 to 3.
    pub fn resolve(
        &mut self,
        received: &[Iq32],
        reference: &[Iq32],
    ) -> Result<Option<u8>, PhyError> {
        let (mut re, mut im) = (0.0, 0.0);
        for (x, r) in received.iter().zip(reference) {
            let (xr, xi) = (f64::from(x.re), f64::from(x.im));
            let (rr, ri) = (f64::from(r.re), f64::from(r.im));
            re += xr * rr + xi * ri;
            im += xi * rr - xr * ri;
        }
        // Real parts of the correlation after undoing 0, 1, 2 and 3 turns.
        let scores = [re, im, -re, -im];
        let mut best = 0;
        for k in 1..4 {
            if scores[k] > scores[best] {
                best = k;
            }
        }
        self.turns = best as u8;
        Ok(Some(self.turns))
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
