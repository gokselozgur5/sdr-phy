use sdr_dsp::{Iq32, PhyError};

/// Common phase error of OFDM symbols, holding the last accepted angle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PhaseTracker {
    phase: f32,
}

impl PhaseTracker {
    /// Last accepted angle in radians, zero before the first one.
    pub fn phase(&self) -> f32 {
        self.phase
    }

    /// Estimate the angle of `sum(received * conj(sent))` over one pilot set,
    /// omitting pairs with a value that is not finite. It lies within `+-pi`
    /// and is not unwrapped.
    ///
    /// A length mismatch, or a sum no larger than `4 * f32::EPSILON` times the
    /// summed `|sent| * |received|`, which is rounding error with no angle to
    /// measure, is [`PhyError::InvalidParameter`] and keeps the previous angle.
    pub fn update(&mut self, sent: &[Iq32], received: &[Iq32]) -> Result<f32, PhyError> {
        if sent.len() != received.len() {
            return Err(PhyError::InvalidParameter("pilot count"));
        }
        let finite = |v: &Iq32| v.re.is_finite() && v.im.is_finite();
        let (mut re, mut im) = (0.0_f64, 0.0_f64);
        let mut power = 0.0_f64;
        for (p, y) in sent.iter().zip(received) {
            if finite(p) && finite(y) {
                let (a, b) = (f64::from(y.re), f64::from(y.im));
                let (c, d) = (f64::from(p.re), f64::from(p.im));
                re += a * c + b * d;
                im += b * c - a * d;
                power += a.hypot(b) * c.hypot(d);
            }
        }
        if re.hypot(im) <= 4.0 * f64::from(f32::EPSILON) * power {
            return Err(PhyError::InvalidParameter("pilot support"));
        }
        self.phase = im.atan2(re) as f32;
        Ok(self.phase)
    }

    /// Update from one pilot set, then correct `data` in place by `exp(-j * phase)`.
    ///
    /// On error the previous angle and `data` remain unchanged.
    pub fn correct(
        &mut self,
        sent: &[Iq32],
        received: &[Iq32],
        data: &mut [Iq32],
    ) -> Result<f32, PhyError> {
        let phase = self.update(sent, received)?;
        let (sin, cos) = phase.sin_cos();
        let turn = Iq32 { re: cos, im: -sin };
        data.iter_mut().for_each(|value| *value = *value * turn);
        Ok(phase)
    }
}
