use sdr_dsp::{Iq32, PhyError};

/// Automatic gain control driven by exponential averaging of input power.
pub struct RmsGain {
    target_rms: f32,
    limits: [f32; 2],
    smoothing: f32,
    power: f64,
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
        })
    }
    /// Applies gain using the updated power estimate. Nonfinite samples pass through unchanged.
    pub fn apply(&mut self, sample: Iq32) -> Iq32 {
        if !sample.re.is_finite() || !sample.im.is_finite() {
            return sample;
        }
        let (re, im) = (f64::from(sample.re), f64::from(sample.im));
        let weight = f64::from(self.smoothing);
        self.power = (1.0 - weight) * self.power + weight * (re * re + im * im);
        let gain = (self.target_rms as f64 / self.power.sqrt())
            .clamp(f64::from(self.limits[0]), f64::from(self.limits[1]));
        Iq32 {
            re: (re * gain) as f32,
            im: (im * gain) as f32,
        }
    }
}
