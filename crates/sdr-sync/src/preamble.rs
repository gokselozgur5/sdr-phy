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

impl sdr_dsp::DspBlock for PreambleDetector {
    type In = Iq32;
    type Out = PreamblePeak;

    /// Consumes the chunk and writes one peak if it improves the stream maximum.
    /// Equal scores retain the earliest start. Empty input produces no output.
    /// On error, including index overflow or a short output slice, state and
    /// output are untouched.
    fn process(&mut self, input: &[Iq32], output: &mut [PreamblePeak]) -> Result<usize, PhyError> {
        let consumed = u64::try_from(input.len())
            .ok()
            .and_then(|len| self.consumed.checked_add(len))
            .ok_or(PhyError::InvalidParameter("preamble index overflow"))?;
        if input
            .iter()
            .any(|sample| !sample.re.is_finite() || !sample.im.is_finite())
        {
            return Err(PhyError::InvalidParameter("non-finite preamble sample"));
        }
        let peak = self.strongest(input);
        if let Some(peak) = peak {
            let slot = output.first_mut().ok_or(PhyError::BufferTooSmall {
                required: 1,
                provided: 0,
            })?;
            *slot = peak;
            self.best_score = peak.score;
        }

        let keep = self.reference.len() - 1;
        let tail = &input[input.len().saturating_sub(keep)..];
        let discard = self.history.len().saturating_sub(keep - tail.len());
        self.history.drain(..discard);
        self.history.extend_from_slice(tail);
        self.consumed = consumed;
        Ok(usize::from(peak.is_some()))
    }

    /// Clears the peak and sample history and restarts indexing at zero.
    fn reset(&mut self) {
        self.history.clear();
        self.consumed = 0;
        self.best_score = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdr_dsp::DspBlock;

    #[test]
    fn index_overflow_leaves_state_and_output_untouched() {
        let sample = Iq32 { re: 1.0, im: 0.0 };
        let mut detector = PreambleDetector::new(&[sample; 2], 1.0).unwrap();
        detector.history.push(sample);
        detector.consumed = u64::MAX - 1;
        let sentinel = PreamblePeak {
            start: 0,
            score: 0.0,
        };
        let mut output = [sentinel];
        assert_eq!(
            detector.process(&[sample; 2], &mut output),
            Err(PhyError::InvalidParameter("preamble index overflow"))
        );
        assert_eq!(output, [sentinel]);
        assert_eq!(detector.process(&[sample], &mut output), Ok(1));
        assert_eq!(output[0].start, u64::MAX - 2);
        assert_eq!(detector.process(&[], &mut []), Ok(0));
    }
}
