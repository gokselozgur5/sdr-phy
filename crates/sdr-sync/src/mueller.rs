use sdr_dsp::{Iq32, PhyError};

/// Causal Mueller and Muller timing error detector for one observation per symbol.
#[derive(Clone, Default)]
pub struct MuellerMullerDetector {
    previous: Option<(Iq32, Iq32)>,
}

impl MuellerMullerDetector {
    /// Observes an interpolated sample and its constellation decision.
    ///
    /// Returns the real part of the previous decision conjugated times the
    /// current sample, minus the current decision conjugated times the previous
    /// sample. Near lock, positive error calls for a later sampling position.
    /// The first observation returns zero. Nonfinite observations clear history.
    pub fn push(&mut self, sample: Iq32, decision: Iq32) -> f64 {
        if ![sample.re, sample.im, decision.re, decision.im]
            .into_iter()
            .all(f32::is_finite)
        {
            self.reset();
            return 0.0;
        }

        match self.previous.replace((sample, decision)) {
            Some((previous, prior_decision)) => {
                dot(prior_decision, sample) - dot(decision, previous)
            }
            None => 0.0,
        }
    }

    /// Discards the previous observation.
    pub fn reset(&mut self) {
        self.previous = None;
    }
}

fn dot(a: Iq32, b: Iq32) -> f64 {
    f64::from(a.re) * f64::from(b.re) + f64::from(a.im) * f64::from(b.im)
}

/// Decision-directed timing feedback for a nominal rate of one input sample per symbol.
///
/// Interpolate at the current fraction and slice the result to a constellation
/// point before passing both values to [Self::push]. Gains scale the raw
/// detector error, so their tuning depends on the sample and constellation scale.
///
/// An erased (exactly zero) sample needs a zero decision. It has no nearest
/// constellation point, and passing one anyway makes the loop drift for the
/// rest of the fade, which in a long fade repeats or loses symbols.
pub struct MuellerMullerTiming {
    detector: MuellerMullerDetector,
    initial_fraction: f64,
    phase: f64,
    drift: f64,
    error: f64,
    proportional_gain: f64,
    integral_gain: f64,
}

impl MuellerMullerTiming {
    /// Starts at phase zero with finite loop gains in [0, 1].
    pub fn new(proportional_gain: f64, integral_gain: f64) -> Result<Self, PhyError> {
        for (gain, name) in [
            (proportional_gain, "proportional_gain"),
            (integral_gain, "integral_gain"),
        ] {
            if !(0.0..=1.0).contains(&gain) {
                return Err(PhyError::InvalidParameter(name));
            }
        }
        Ok(Self {
            detector: MuellerMullerDetector::default(),
            initial_fraction: 0.0,
            phase: 0.0,
            drift: 0.0,
            error: 0.0,
            proportional_gain,
            integral_gain,
        })
    }

    /// Starts centered acquisition for a stream at two samples per symbol
    /// with an unknown delay in the interval [0, one symbol).
    ///
    /// Use input sample 1 only as the time reference for the acquisition budget.
    /// Start with cursor zero and interpolate at
    /// `1 + 2 * (cursor + fractional_phase())`, initially sample 2.
    /// This first interpolated observation primes the detector with zero error,
    /// so the next center is sample 4. Advance the cursor by the return value
    /// of [Self::push] after each observation and keep the same sample origin.
    pub fn centered_acquisition(
        proportional_gain: f64,
        integral_gain: f64,
    ) -> Result<Self, PhyError> {
        Self::new(proportional_gain, integral_gain)?.with_initial_fraction(0.5)
    }

    /// Sets the starting and reset interpolation fraction in [0, 1).
    /// Clears any accumulated feedback and previous observation.
    pub fn with_initial_fraction(mut self, fraction: f64) -> Result<Self, PhyError> {
        if !(0.0..1.0).contains(&fraction) {
            return Err(PhyError::InvalidParameter("initial_fraction"));
        }
        self.initial_fraction = fraction;
        self.reset();
        Ok(self)
    }

    /// Returns the next interpolation fraction in [0, 1), in input samples.
    pub fn fractional_phase(&self) -> f64 {
        self.phase
    }

    /// Returns the detector error that drove the last [Self::push].
    ///
    /// It is zero before the first observation and after a reset. To trace a
    /// stream, add each returned advance to a cursor and log it with this
    /// error and [Self::fractional_phase].
    pub fn timing_error(&self) -> f64 {
        self.error
    }

    /// Updates the loop and returns the number of input intervals to advance.
    /// The advance is relative to the left endpoint of the current interpolation
    /// interval. Zero reuses that interval, and two skips the following interval.
    /// Use the updated fraction within the resulting interval.
    /// For an erased (exactly zero) sample, pass a zero decision: a
    /// constellation point there makes the loop drift for the rest of the fade.
    /// Both accumulated drift and total period correction are bounded to ±0.25 samples.
    pub fn push(&mut self, sample: Iq32, decision: Iq32) -> usize {
        let error = self.detector.push(sample, decision);
        self.error = error;
        self.drift = (self.drift + self.integral_gain * error).clamp(-0.25, 0.25);
        let position =
            self.phase + (self.drift + self.proportional_gain * error).clamp(-0.25, 0.25);
        let whole = position.floor();
        // Wrapping a tiny negative offset can round up to 1.0.
        self.phase = (position - whole).min(1.0 - f64::EPSILON / 2.0);
        (1 + whole as i32) as usize
    }

    /// Updates from a batch of already interpolated (sample, decision) pairs.
    ///
    /// Writes one (integer advance, fractional phase) pair per observation.
    /// A short output buffer leaves the loop and output untouched.
    /// Use [Self::push] when each interpolation depends on the preceding update.
    pub fn process(
        &mut self,
        input: &[(Iq32, Iq32)],
        output: &mut [(usize, f64)],
    ) -> Result<usize, PhyError> {
        if output.len() < input.len() {
            return Err(PhyError::BufferTooSmall {
                required: input.len(),
                provided: output.len(),
            });
        }

        for (&(sample, decision), position) in input.iter().zip(output) {
            let advance = self.push(sample, decision);
            *position = (advance, self.fractional_phase());
        }
        Ok(input.len())
    }

    /// Restores the initial fraction and clears drift and decision history.
    pub fn reset(&mut self) {
        self.phase = self.initial_fraction;
        self.drift = 0.0;
        self.error = 0.0;
        self.detector.reset();
    }
}
