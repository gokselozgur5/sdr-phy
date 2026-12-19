use sdr_dsp::{DspBlock, Iq32, PhyError};

/// Streaming four-point cubic Lagrange interpolation in Farrow form.
///
/// For the neighborhood `[x[n-1], x[n], x[n+1], x[n+2]]`, the output
/// estimates `x[n + fraction]` when `x[n+2]` arrives. The delay relative
/// to the newest input is `2 - fraction` samples. The first three inputs
/// only fill the neighborhood, and each subsequent input produces one output.
#[derive(Clone)]
pub struct CubicFarrow {
    fraction: f32,
    history: [Iq32; 3],
    filled: usize,
}

impl CubicFarrow {
    /// Configures an initial fractional position in the inclusive range [0, 1].
    pub fn new(fraction: f32) -> Result<Self, PhyError> {
        let mut filter = Self {
            fraction: 0.0,
            history: [Iq32::default(); 3],
            filled: 0,
        };
        filter.set_fraction(fraction)?;
        Ok(filter)
    }

    /// Sets the fraction for subsequent outputs while preserving sample history.
    /// An invalid fraction leaves the current configuration unchanged.
    pub fn set_fraction(&mut self, fraction: f32) -> Result<(), PhyError> {
        if !(0.0..=1.0).contains(&fraction) {
            return Err(PhyError::InvalidParameter("fraction"));
        }
        self.fraction = fraction;
        Ok(())
    }

    /// Consumes one sample and returns an output once four samples are available.
    pub fn push(&mut self, sample: Iq32) -> Option<Iq32> {
        let window = self.push_window(sample)?;
        Some(Self::interpolate(window, self.fraction))
    }

    pub(crate) fn push_window(&mut self, sample: Iq32) -> Option<[Iq32; 4]> {
        if self.filled < 3 {
            self.history[self.filled] = sample;
            self.filled += 1;
            return None;
        }
        let [a, b, c] = self.history;
        self.history = [b, c, sample];
        Some([a, b, c, sample])
    }

    pub(crate) fn interpolate([a, b, c, d]: [Iq32; 4], fraction: f32) -> Iq32 {
        if fraction == 0.0 {
            return b;
        }
        if fraction == 1.0 {
            return c;
        }
        let t = f64::from(fraction);
        let cubic = |a: f32, b: f32, c: f32, d: f32| {
            let [a, b, c, d] = [a, b, c, d].map(f64::from);
            let slope = (-2.0 * a - 3.0 * b + 6.0 * c - d) / 6.0;
            let quadratic = (a - 2.0 * b + c) / 2.0;
            let cubic = (-a + 3.0 * b - 3.0 * c + d) / 6.0;
            (b + t * (slope + t * (quadratic + t * cubic))) as f32
        };
        Iq32 {
            re: cubic(a.re, b.re, c.re, d.re),
            im: cubic(a.im, b.im, c.im, d.im),
        }
    }
}

impl DspBlock for CubicFarrow {
    type In = Iq32;
    type Out = Iq32;

    /// Consumes the entire input on success and returns the number of outputs written.
    /// Insufficient capacity leaves both the history and output untouched.
    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        let required = input.len().saturating_sub(3 - self.filled);
        if output.len() < required {
            return Err(PhyError::BufferTooSmall {
                required,
                provided: output.len(),
            });
        }
        let mut written = 0;
        for &sample in input {
            if let Some(interpolated) = self.push(sample) {
                output[written] = interpolated;
                written += 1;
            }
        }
        Ok(required)
    }

    /// Discards the sample history and retains the configured fraction.
    fn reset(&mut self) {
        self.filled = 0;
    }
}
