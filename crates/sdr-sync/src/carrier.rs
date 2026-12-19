use sdr_dsp::PhyError;

use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Symbol constellation used to make carrier phase decisions.
#[derive(Clone, Copy, Debug)]
pub enum Psk {
    /// BPSK with symbols on the real axis.
    Bpsk,
    /// QPSK with symbols on the diagonals.
    Qpsk,
}

impl Psk {
    /// Returns the signed phase error from the nearest symbol in radians.
    ///
    /// The input angle increases counterclockwise. The result is ambiguous
    /// modulo pi for BPSK and pi/2 for QPSK. At decision boundaries, the higher
    /// angle is selected. A nonfinite angle produces a nonfinite result.
    pub fn phase_error(self, angle: f64) -> f64 {
        match self {
            Self::Bpsk => ((angle % PI) + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2,
            Self::Qpsk => angle.rem_euclid(FRAC_PI_2) - TAU / 8.0,
        }
    }
}

/// Validated proportional and integral gains and a symmetric frequency limit.
#[derive(Clone, Copy, Debug)]
pub struct CostasGains {
    kp: f64,
    ki: f64,
    max_frequency: f64,
}

impl CostasGains {
    /// Proportional gain `kp` and integral gain `ki` are in (0, 1].
    /// The integrator limit is in radians per symbol, in (0, pi].
    pub fn new(kp: f64, ki: f64, max_frequency: f64) -> Result<Self, PhyError> {
        for (name, value, max) in [
            ("kp", kp, 1.0),
            ("ki", ki, 1.0),
            ("max_frequency", max_frequency, PI),
        ] {
            if !(0.0 < value && value <= max) {
                return Err(PhyError::InvalidParameter(name));
            }
        }
        Ok(Self {
            kp,
            ki,
            max_frequency,
        })
    }

    /// Returns the proportional gain, integral gain, and frequency limit.
    pub fn values(self) -> (f64, f64, f64) {
        (self.kp, self.ki, self.max_frequency)
    }
}
