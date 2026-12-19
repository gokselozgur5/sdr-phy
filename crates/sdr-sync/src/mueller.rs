use sdr_dsp::Iq32;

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
