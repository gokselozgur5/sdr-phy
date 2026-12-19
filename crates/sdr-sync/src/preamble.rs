//! Streaming detection of a known complex preamble.

use sdr_dsp::{Iq32, PhyError};

/// A preamble match and its normalized correlation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreamblePeak {
    /// Zero-based sample index since construction or reset.
    pub start: u64,
    /// Magnitude of the normalized complex correlation, in [0, 1].
    pub score: f64,
}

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

impl PreambleDetector {
    fn strongest(&self, input: &[Iq32]) -> Option<PreamblePeak> {
        let history_len = self.history.len();
        let missing = self.reference.len() - 1 - history_len;
        let base = self.consumed - history_len as u64;
        let mut best = None;
        let mut best_score = self.best_score;
        for offset in 0..input.len().saturating_sub(missing) {
            let samples = self
                .history
                .iter()
                .skip(offset)
                .chain(input.iter().skip(offset.saturating_sub(history_len)));
            let score = self.score(samples);
            if score >= self.threshold && score > best_score {
                best = Some(PreamblePeak {
                    start: base + offset as u64,
                    score,
                });
                best_score = score;
            }
        }
        best
    }

    fn score<'a>(&self, samples: impl Iterator<Item = &'a Iq32>) -> f64 {
        let (mut real, mut imag, mut energy) = (0.0_f64, 0.0_f64, 0.0_f64);
        for (reference, sample) in self.reference.iter().zip(samples) {
            let (a, b) = (f64::from(reference.re), f64::from(reference.im));
            let (x, y) = (f64::from(sample.re), f64::from(sample.im));
            real += a * x + b * y;
            imag += a * y - b * x;
            energy += x * x + y * y;
        }
        if energy == 0.0 {
            return 0.0;
        }
        (real.hypot(imag) / (self.reference_energy * energy).sqrt()).min(1.0)
    }
}
