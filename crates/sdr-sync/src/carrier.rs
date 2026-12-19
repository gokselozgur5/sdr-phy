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
