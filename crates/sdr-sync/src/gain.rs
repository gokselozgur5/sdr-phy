use sdr_dsp::{DspBlock, Iq32, PhyError};

#[derive(Clone, Copy)]
enum Adaptation {
    Tracking,
    Held,
    Resuming,
}

/// Automatic gain control driven by exponential averaging of input power.
pub struct RmsGain {
    target_rms: f32,
    limits: [f32; 2],
    smoothing: f32,
    power: f64,
    adaptation: Adaptation,
}

impl RmsGain {
    /// Starts with zero estimated power. Limits are [minimum, maximum] linear gain.
    /// Smoothing is the weight of the newest sample in (0, 1].
    pub fn new(target_rms: f32, limits: [f32; 2], smoothing: f32) -> Result<Self, PhyError> {
        let [min, max] = limits;
        if !target_rms.is_finite() || target_rms <= 0.0 {
            return Err(PhyError::InvalidParameter("target_rms"));
        }
        if !min.is_finite() || !max.is_finite() || min <= 0.0 || min > max {
            return Err(PhyError::InvalidParameter("gain_limits"));
        }
        if !(0.0 < smoothing && smoothing <= 1.0) {
            return Err(PhyError::InvalidParameter("smoothing"));
        }
        Ok(Self {
            target_rms,
            limits,
            smoothing,
            power: 0.0,
            adaptation: Adaptation::Tracking,
        })
    }

    /// Freezes the power estimate until released, while continuing to apply gain.
    /// The first finite sample after release still receives the held gain.
    /// A hold request is ignored, and tracking continues, while
    /// `target_rms / sqrt(power)` is strictly greater than the maximum gain,
    /// which also covers a zero estimate. A genuinely weak signal that is
    /// clipped at maximum gain therefore cannot be held.
    /// A hold already active and a release are not affected by this rule.
    pub fn set_hold(&mut self, hold: bool) {
        let required = f64::from(self.target_rms) / self.power.sqrt();
        let clipped = required > f64::from(self.limits[1]);
        self.adaptation = match (hold, self.adaptation) {
            (true, state) if clipped => state,
            (true, _) => Adaptation::Held,
            (false, Adaptation::Held) => Adaptation::Resuming,
            (false, state) => state,
        };
    }

    /// Returns whether the power estimate is currently frozen by a hold.
    pub fn is_held(&self) -> bool {
        matches!(self.adaptation, Adaptation::Held)
    }

    /// Applies gain using the power estimate, which is updated first while tracking.
    /// While held, and for the first sample after release, the held estimate applies.
    /// Finite samples saturate per component at `±f32::MAX`.
    /// Nonfinite samples pass through unchanged.
    pub fn apply(&mut self, sample: Iq32) -> Iq32 {
        if !sample.re.is_finite() || !sample.im.is_finite() {
            return sample;
        }
        let (re, im) = (f64::from(sample.re), f64::from(sample.im));
        let mut gain_power = self.power;
        if !matches!(self.adaptation, Adaptation::Held) {
            let weight = f64::from(self.smoothing);
            self.power = (1.0 - weight) * self.power + weight * (re * re + im * im);
        }
        match self.adaptation {
            Adaptation::Tracking => gain_power = self.power,
            Adaptation::Held => {}
            Adaptation::Resuming => self.adaptation = Adaptation::Tracking,
        }
        let gain = (self.target_rms as f64 / gain_power.sqrt())
            .clamp(f64::from(self.limits[0]), f64::from(self.limits[1]));
        let max = f64::from(f32::MAX);
        Iq32 {
            re: (re * gain).clamp(-max, max) as f32,
            im: (im * gain).clamp(-max, max) as f32,
        }
    }
}

impl DspBlock for RmsGain {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        if output.len() < input.len() {
            return Err(PhyError::BufferTooSmall {
                required: input.len(),
                provided: output.len(),
            });
        }
        for (&sample, adjusted) in input.iter().zip(output) {
            *adjusted = self.apply(sample);
        }
        Ok(input.len())
    }

    /// Clears the estimate and hold state while retaining the configuration.
    fn reset(&mut self) {
        self.power = 0.0;
        self.adaptation = Adaptation::Tracking;
    }
}
