use sdr_dsp::{DspBlock, Iq32, PhyError};

use crate::farrow::CubicFarrow;

fn validate_gain(name: &'static str, gain: f32) -> Result<(), PhyError> {
    if gain.is_finite() && gain > 0.0 {
        Ok(())
    } else {
        Err(PhyError::InvalidParameter(name))
    }
}

/// Streaming symbol timing for complex baseband sampled at two samples per symbol.
#[derive(Clone)]
pub struct GardnerTiming {
    farrow: CubicFarrow,
    next: f64,
    initial_fraction: f64,
    at_center: bool,
    gain: f64,
    previous: Option<Iq32>,
    midpoint: Iq32,
    error: f64,
    half_period: f64,
}

impl GardnerTiming {
    /// Starts the first symbol at input position `1 + initial_fraction`.
    /// It is emitted when the fourth sample arrives, a delay of
    /// `2 - initial_fraction` input samples relative to the symbol position.
    ///
    /// Gain is positive and finite. The loop limits each half-period adjustment
    /// to ±0.25 input samples around the nominal one-sample half-period.
    pub fn new(initial_fraction: f32, gain: f32) -> Result<Self, PhyError> {
        if !(0.0..1.0).contains(&initial_fraction) {
            return Err(PhyError::InvalidParameter("initial_fraction"));
        }
        validate_gain("gain", gain)?;
        Ok(Self {
            farrow: CubicFarrow::new(0.0)?,
            next: f64::from(initial_fraction),
            initial_fraction: f64::from(initial_fraction),
            at_center: true,
            gain: f64::from(gain),
            previous: None,
            midpoint: Iq32::default(),
            error: 0.0,
            half_period: 1.0,
        })
    }

    /// Returns the last detector error, or zero before the second center.
    ///
    /// The error is the real part of `(previous - current) * conj(midpoint)`.
    /// Near lock, an early estimate on a symbol transition gives a positive
    /// error and delays subsequent positions. A late estimate advances them.
    /// Nonfinite detector results are treated as zero.
    pub fn timing_error(&self) -> f64 {
        self.error
    }

    /// Returns the next symbol center's fractional position in input samples.
    ///
    /// This wraps at input sample boundaries. The integer part is carried
    /// internally so crossing a boundary preserves the center and midpoint order.
    pub fn fractional_phase(&self) -> f64 {
        let center = if self.at_center {
            self.next
        } else {
            self.next + self.half_period
        };
        center.fract()
    }

    /// Consumes one sample and returns a symbol when a center is available.
    pub fn push(&mut self, sample: Iq32) -> Option<Iq32> {
        let window = self.farrow.push_window(sample)?;
        let mut symbol = None;
        // Each window owns [0, 1). A short half-period can put both a
        // midpoint and a center in one window, but never two centers.
        while self.next < 1.0 {
            let interpolated = CubicFarrow::interpolate(window, self.next as f32);
            if self.at_center {
                self.update(interpolated);
                symbol = Some(interpolated);
            } else {
                self.midpoint = interpolated;
            }
            self.at_center = !self.at_center;
            self.next += self.half_period;
        }
        self.next -= 1.0;
        symbol
    }

    fn update(&mut self, center: Iq32) {
        if let Some(previous) = self.previous.replace(center) {
            let error = (f64::from(previous.re) - f64::from(center.re))
                * f64::from(self.midpoint.re)
                + (f64::from(previous.im) - f64::from(center.im)) * f64::from(self.midpoint.im);
            self.error = if error.is_finite() { error } else { 0.0 };
            self.half_period = 1.0 + (self.gain * self.error).clamp(-0.25, 0.25);
        }
    }
}

impl DspBlock for GardnerTiming {
    type In = Iq32;
    type Out = Iq32;

    /// Consumes all input on success. A short buffer leaves state and output untouched.
    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        // Centers are at least 1.5 input samples apart, so at most ceil(2n/3)
        // can fall within n interpolation windows.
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
        for symbol in input.iter().filter_map(|&sample| self.push(sample)) {
            output[written] = symbol;
            written += 1;
        }
        Ok(written)
    }

    /// Restores the initial timing and discards the interpolation and detector history.
    fn reset(&mut self) {
        self.farrow.reset();
        self.next = self.initial_fraction;
        self.at_center = true;
        self.previous = None;
        self.midpoint = Iq32::default();
        self.error = 0.0;
        self.half_period = 1.0;
    }
}
