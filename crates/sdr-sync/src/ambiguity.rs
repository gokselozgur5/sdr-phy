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
    ///
    /// Scores are correlations normalized by both signal energies, in [-1, 1].
    /// The best one must exceed the runner-up by more than `margin`, which
    /// must be finite and non-negative. A tie never wins, even at zero.
    pub fn new(margin: f64) -> Result<Self, PhyError> {
        if !(margin.is_finite() && margin >= 0.0) {
            return Err(PhyError::InvalidParameter("ambiguity margin"));
        }
        Ok(Self { margin, turns: 0 })
    }

    /// Correlates aligned symbols with the reference and returns the rotation
    /// of `received` in counterclockwise quarter-turns, from 0 to 3.
    ///
    /// Returns `None` and keeps the held decision when no score clearly wins,
    /// including when either signal has no energy. Empty, unequal-length or
    /// nonfinite inputs are errors and also keep the held decision.
    pub fn resolve(
        &mut self,
        received: &[Iq32],
        reference: &[Iq32],
    ) -> Result<Option<u8>, PhyError> {
        if received.is_empty() || received.len() != reference.len() {
            return Err(PhyError::InvalidParameter("ambiguity input length"));
        }
        let (mut re, mut im) = (0.0, 0.0);
        let (mut received_energy, mut reference_energy) = (0.0, 0.0);
        for (x, r) in received.iter().zip(reference) {
            let (xr, xi) = (f64::from(x.re), f64::from(x.im));
            let (rr, ri) = (f64::from(r.re), f64::from(r.im));
            if ![xr, xi, rr, ri].into_iter().all(f64::is_finite) {
                return Err(PhyError::InvalidParameter("non-finite ambiguity sample"));
            }
            received_energy += xr * xr + xi * xi;
            reference_energy += rr * rr + ri * ri;
            re += xr * rr + xi * ri;
            im += xi * rr - xr * ri;
        }
        // Real parts of the correlation after undoing 0, 1, 2 and 3 turns.
        let scores = [re, im, -re, -im];
        let (mut best, mut runner_up) = (0, f64::NEG_INFINITY);
        for k in 1..4 {
            if scores[k] > scores[best] {
                runner_up = scores[best];
                best = k;
            } else {
                runner_up = runner_up.max(scores[k]);
            }
        }
        let norm = f64::sqrt(received_energy) * f64::sqrt(reference_energy);
        let lead = (scores[best] - runner_up) / norm;
        // Zero energy gives a NaN lead, which must not count as a win.
        if norm == 0.0 || lead <= self.margin {
            return Ok(None);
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
