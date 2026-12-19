use sdr_dsp::{Iq32, PhyError};

/// Streaming four-point cubic Lagrange interpolation.
pub struct CubicFarrow {
    fraction: f32,
    history: [Iq32; 3],
    filled: usize,
}

impl CubicFarrow {
    pub fn new(fraction: f32) -> Result<Self, PhyError> {
        if !(0.0..=1.0).contains(&fraction) {
            return Err(PhyError::InvalidParameter("fraction"));
        }
        Ok(Self {
            fraction,
            history: [Iq32::default(); 3],
            filled: 0,
        })
    }
    /// Consumes one sample and returns an output once four samples are available.
    pub fn push(&mut self, sample: Iq32) -> Option<Iq32> {
        if self.filled < 3 {
            self.history[self.filled] = sample;
            self.filled += 1;
            return None;
        }
        let [a, b, c] = self.history;
        let t = f64::from(self.fraction);
        let cubic = |a: f32, b: f32, c: f32, d: f32| {
            let [a, b, c, d] = [a, b, c, d].map(f64::from);
            let slope = (-2.0 * a - 3.0 * b + 6.0 * c - d) / 6.0;
            let quadratic = (a - 2.0 * b + c) / 2.0;
            let cubic = (-a + 3.0 * b - 3.0 * c + d) / 6.0;
            (b + t * (slope + t * (quadratic + t * cubic))) as f32
        };
        let interpolated = Iq32 {
            re: cubic(a.re, b.re, c.re, sample.re),
            im: cubic(a.im, b.im, c.im, sample.im),
        };
        self.history = [b, c, sample];
        Some(interpolated)
    }
}
