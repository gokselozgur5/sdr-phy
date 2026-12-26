use sdr_dsp::{DspBlock, Iq32, PhyError};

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

/// Carrier lock detector with hysteresis and consecutive-symbol dwell.
#[derive(Clone, Copy, Debug)]
pub struct CarrierLock {
    enter: f64,
    exit: f64,
    dwell: usize,
    run: usize,
    locked: bool,
}

impl CarrierLock {
    /// Phase error thresholds are in radians with `0 < enter < exit`, both
    /// finite. `dwell` is the nonzero number of consecutive symbols needed to
    /// change state.
    pub fn new(enter: f64, exit: f64, dwell: usize) -> Result<Self, PhyError> {
        let invalid = |name| Err(PhyError::InvalidParameter(name));
        if !(enter.is_finite() && enter > 0.0) {
            return invalid("enter");
        }
        if !(exit.is_finite() && exit > enter) {
            return invalid("exit");
        }
        if dwell == 0 {
            return invalid("dwell");
        }
        Ok(Self {
            enter,
            exit,
            dwell,
            run: 0,
            locked: false,
        })
    }

    /// Observes one phase error by magnitude and returns the lock state.
    ///
    /// Lock needs errors at most `enter`; unlock needs errors above `exit`.
    /// A nonfinite error never counts toward lock and counts as excess.
    pub fn update(&mut self, error: f64) -> bool {
        let magnitude = error.abs();
        let leaving = if self.locked {
            !magnitude.is_finite() || magnitude > self.exit
        } else {
            magnitude <= self.enter
        };
        self.run = if leaving { self.run + 1 } else { 0 };
        if self.run == self.dwell {
            self.locked = !self.locked;
            self.run = 0;
        }
        self.locked
    }

    /// Returns whether the carrier is currently locked.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Clears the lock state and the dwell counter.
    pub fn reset(&mut self) {
        self.locked = false;
        self.run = 0;
    }
}

/// Second-order decision-directed Costas loop for one sample per PSK symbol.
///
/// Positive input frequency rotates counterclockwise. The loop subtracts its
/// phase estimate from the current symbol and applies feedback to the next one.
pub struct CostasLoop {
    psk: Psk,
    gains: CostasGains,
    phase: f64,
    frequency: f64,
}

impl CostasLoop {
    /// Starts at zero phase and frequency.
    pub fn new(psk: Psk, gains: CostasGains) -> Self {
        Self {
            psk,
            gains,
            phase: 0.0,
            frequency: 0.0,
        }
    }

    /// Corrects one symbol. Zero and nonfinite input pass through while the
    /// oscillator advances at the current frequency without feedback.
    /// Finite output components saturate at the limits of `f32`.
    pub fn track(&mut self, sample: Iq32) -> Iq32 {
        let (re, im) = (f64::from(sample.re), f64::from(sample.im));
        let mut corrected = sample;
        let mut error = 0.0;
        if re.is_finite() && im.is_finite() && (re != 0.0 || im != 0.0) {
            let (sin, cos) = self.phase.sin_cos();
            let (i, q) = (re * cos + im * sin, im * cos - re * sin);
            error = self.psk.phase_error(q.atan2(i));
            let max = f64::from(f32::MAX);
            corrected = Iq32 {
                re: i.clamp(-max, max) as f32,
                im: q.clamp(-max, max) as f32,
            };
        }
        let (kp, ki, limit) = self.gains.values();
        self.frequency = (self.frequency + ki * error).clamp(-limit, limit);
        self.phase = (self.phase + self.frequency + kp * error).rem_euclid(TAU);
        corrected
    }

    /// Seeds the frequency, in radians per symbol, from a coarse estimate.
    /// Phase is kept. A nonfinite value or one beyond the gains' frequency
    /// limit is rejected and leaves the loop unchanged.
    pub fn seed_frequency(&mut self, frequency: f64) -> Result<(), PhyError> {
        if !(frequency.is_finite() && frequency.abs() <= self.gains.max_frequency) {
            return Err(PhyError::InvalidParameter("frequency"));
        }
        self.frequency = frequency;
        Ok(())
    }

    /// Returns the signed frequency estimate in radians per symbol.
    pub fn frequency(&self) -> f64 {
        self.frequency
    }
}

impl DspBlock for CostasLoop {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        if output.len() < input.len() {
            return Err(PhyError::BufferTooSmall {
                required: input.len(),
                provided: output.len(),
            });
        }
        for (&sample, corrected) in input.iter().zip(output) {
            *corrected = self.track(sample);
        }
        Ok(input.len())
    }

    /// Clears phase and frequency estimates.
    fn reset(&mut self) {
        self.phase = 0.0;
        self.frequency = 0.0;
    }
}
