use sdr_dsp::{DspBlock, Iq32, PhyError};

// Two cascaded [-0.25, 0, 0.5, 0, -0.25] stages, with zero taps omitted.
const TAPS: [f32; 5] = [0.0625, -0.25, 0.375, -0.25, 0.0625];

#[derive(Clone, Default)]
struct BandEdge {
    history: [Iq32; 9],
}

impl BandEdge {
    fn push(&mut self, sample: Iq32) -> Iq32 {
        self.history.rotate_right(1);
        self.history[0] = sample;
        let mut output = Iq32::default();
        for (&tap, sample) in TAPS.iter().zip(self.history.iter().step_by(2)) {
            output.re += tap * sample.re;
            output.im += tap * sample.im;
        }
        output
    }
}

/// Centered Gardner timing at two input samples per symbol.
/// Count raw sample 1 as the uncorrected anchor. The first report is sample 2
/// (the midpoint of [1, 3]), emitted at sample 8 after consuming 4.5 symbols.
#[derive(Clone)]
pub struct GardnerAcquisition {
    timing: crate::gardner::GardnerTiming,
    filter: BandEdge,
    input_index: u64,
}

impl GardnerAcquisition {
    /// Configures the tracking loop. The handoff count includes the first report.
    pub fn new(
        acquisition_gain: f32,
        acquisition_centers: usize,
        proportional_gain: f32,
        integral_gain: f32,
    ) -> Result<Self, PhyError> {
        Ok(Self {
            timing: crate::gardner::GardnerTiming::with_tracking(
                0.0,
                acquisition_gain,
                acquisition_centers,
                proportional_gain,
                integral_gain,
            )?,
            filter: BandEdge::default(),
            input_index: 0,
        })
    }

    /// Returns a center position measured in samples from the original input origin.
    pub fn push(&mut self, sample: Iq32) -> Option<f64> {
        const GROUP_DELAY: u64 = 4;
        const FARROW_DELAY: u64 = 2;
        let index = self.input_index;
        self.input_index = index.saturating_add(1);
        let filtered = self.filter.push(sample);
        if index <= GROUP_DELAY {
            return None;
        }
        let fraction = self.timing.fractional_phase();
        self.timing.push(filtered)?;
        Some((index - GROUP_DELAY - FARROW_DELAY) as f64 + fraction)
    }
}

impl DspBlock for GardnerAcquisition {
    type In = Iq32;
    type Out = f64;

    /// Consumes all input on success. A short buffer leaves state and output untouched.
    fn process(&mut self, input: &[Iq32], output: &mut [f64]) -> Result<usize, PhyError> {
        // Centers cannot be closer than 1.5 samples.
        if output.len() < input.len() - input.len() / 3 {
            let mut preview = self.clone();
            let required = input
                .iter()
                .filter_map(|&sample| preview.push(sample))
                .count();
            if output.len() < required {
                return Err(PhyError::BufferTooSmall {
                    required,
                    provided: output.len(),
                });
            }
        }

        let mut written = 0;
        for position in input.iter().filter_map(|&sample| self.push(sample)) {
            output[written] = position;
            written += 1;
        }
        Ok(written)
    }

    /// Restores the input origin and clears the filter and tracking history.
    fn reset(&mut self) {
        self.timing.reset();
        self.filter = BandEdge::default();
        self.input_index = 0;
    }
}

/// Online least-squares fit for a constant-rate symbol clock.
/// Supply observed centers in input-sample units starting at symbol 1,
/// excluding the uncorrected anchor at symbol 0.
#[derive(Clone, Default)]
pub struct LinearSymbolClock {
    count: usize,
    last: f64,
    mean: f64,
    cross: f64,
}

impl LinearSymbolClock {
    /// Adds a strictly increasing finite center, leaving the fit intact on error.
    pub fn push(&mut self, position: f64) -> Result<(), PhyError> {
        if !position.is_finite() || (self.count != 0 && position <= self.last) {
            return Err(PhyError::InvalidParameter("position"));
        }
        // Keep both the count and count + 1 exactly representable as f64.
        if self.count == usize::MAX || self.count as u64 >= (1_u64 << 53) - 1 {
            return Err(PhyError::InvalidParameter("observation count"));
        }

        let count = self.count + 1;
        let delta = position - self.mean;
        let mean = self.mean + delta / count as f64;
        let cross = self.cross + (self.count as f64 * 0.5) * delta;
        let next = Self {
            count,
            last: position,
            mean,
            cross,
        };
        if !mean.is_finite()
            || !cross.is_finite()
            || next.position_at(1).is_none()
            || next.position_at(count).is_none()
        {
            return Err(PhyError::InvalidParameter("clock fit"));
        }
        *self = next;
        Ok(())
    }

    /// Estimates an observed 1-based symbol using all centers received so far.
    ///
    /// For bounded lookahead of at most `limit` centers, query symbol `j`
    /// when `j + min(j - 1, limit)` centers have arrived.
    pub fn position_at(&self, symbol: usize) -> Option<f64> {
        if symbol == 0 || symbol > self.count {
            return None;
        }
        if self.count == 1 {
            return Some(self.last);
        }
        let n = self.count as f64;
        let slope = self.cross / (n * (n * n - 1.0) / 12.0);
        let position = self.mean + (symbol as f64 - (n + 1.0) * 0.5) * slope;
        position.is_finite().then_some(position)
    }

    /// Clears all observations and restarts numbering at symbol 1.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_edge_impulse_response() {
        let mut filter = BandEdge::default();
        for (index, coefficient) in [1, 0, -4, 0, 6, 0, -4, 0, 1, 0].into_iter().enumerate() {
            let sample = if index == 0 {
                Iq32 { re: 1.0, im: -2.0 }
            } else {
                Iq32::default()
            };
            let tap = coefficient as f32 / 16.0;
            assert_eq!(
                filter.push(sample),
                Iq32 {
                    re: tap,
                    im: -2.0 * tap
                }
            );
        }
    }
}
