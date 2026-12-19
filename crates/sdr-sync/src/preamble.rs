//! Streaming detection of a known complex preamble.

use sdr_dsp::{Iq32, PhyError};

/// Tracks the strongest preamble match across calls.
pub struct PreambleDetector {
    reference: Vec<Iq32>,
    reference_energy: f64,
    threshold: f64,
    history: Vec<Iq32>,
    consumed: u64,
    best_score: f64,
}

impl PreambleDetector {
    /// Accepts scores at or above the finite threshold in (0, 1].
    /// The reference must be nonempty, finite and have positive energy.
    pub fn new(reference: &[Iq32], threshold: f64) -> Result<Self, PhyError> {
        if !(0.0 < threshold && threshold <= 1.0) {
            return Err(PhyError::InvalidParameter("preamble threshold"));
        }
        let mut reference_energy = 0.0;
        for sample in reference {
            let (re, im) = (f64::from(sample.re), f64::from(sample.im));
            if !re.is_finite() || !im.is_finite() {
                return Err(PhyError::InvalidParameter("non-finite reference sample"));
            }
            reference_energy += re * re + im * im;
        }
        if reference_energy == 0.0 {
            return Err(PhyError::InvalidParameter("preamble reference energy"));
        }
        Ok(Self {
            reference: reference.to_vec(),
            reference_energy,
            threshold,
            history: Vec::with_capacity(reference.len() - 1),
            consumed: 0,
            best_score: 0.0,
        })
    }
}
