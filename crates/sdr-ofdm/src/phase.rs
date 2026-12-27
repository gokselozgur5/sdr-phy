use sdr_dsp::{Iq32, PhyError};
use std::f64::consts::{PI, TAU};

/// Common phase error of OFDM symbols, unwrapped across symbols.
///
/// Each accepted angle is taken within `pi` of the previous one, so a true
/// change above `pi` between symbols aliases. Under a constant offset the angle
/// grows without bound, and the resolution of its `f32` readout falls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PhaseTracker {
    phase: f64,
}

impl PhaseTracker {
    /// Last accepted angle in radians, zero before the first one.
    pub fn phase(&self) -> f32 {
        self.phase as f32
    }

    /// Forget the angle, so the next accepted one lies within `+-pi`.
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Estimate the angle of `sum(received * conj(sent))` over one pilot set,
    /// omitting pairs with a value that is not finite, and unwrap it against the
    /// previous angle. The first one lies within `+-pi`.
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
        let mut raw = im.atan2(re);
        let step = raw - self.phase;
        if step.abs() > PI {
            raw -= TAU * (step / TAU).round();
        }
        self.phase = raw;
        Ok(self.phase())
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
        let (sin, cos) = self.phase.sin_cos();
        let turn = Iq32 {
            re: cos as f32,
            im: -sin as f32,
        };
        data.iter_mut().for_each(|value| *value = *value * turn);
        Ok(phase)
    }
}
