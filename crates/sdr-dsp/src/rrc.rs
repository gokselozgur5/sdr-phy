use crate::PhyError;

/// A root-raised-cosine pulse design on a centered sample grid.
#[derive(Clone, Copy, Debug)]
pub struct RrcDesign {
    roll_off: f64,
    samples_per_symbol: usize,
    delay: usize,
}

impl RrcDesign {
    /// Validates a roll-off in [0, 1] and positive sampling rate and span.
    ///
    /// The span is the distance between the first and last tap in symbols.
    /// Its product with the samples per symbol must be even to center a tap.
    pub fn new(roll_off: f64, samples_per_symbol: usize, span: usize) -> Result<Self, PhyError> {
        if !(0.0..=1.0).contains(&roll_off) {
            return Err(PhyError::InvalidParameter("roll_off"));
        }
        if samples_per_symbol == 0 {
            return Err(PhyError::InvalidParameter("samples_per_symbol"));
        }
        let intervals = samples_per_symbol
            .checked_mul(span)
            .ok_or(PhyError::InvalidParameter(if samples_per_symbol > span {
                "samples_per_symbol"
            } else {
                "span"
            }))?;
        if intervals == 0 || intervals % 2 != 0 {
            return Err(PhyError::InvalidParameter("span"));
        }
        Ok(Self {
            roll_off,
            samples_per_symbol,
            delay: intervals / 2,
        })
    }

    /// Returns the roll-off and samples per symbol.
    pub fn sampling(&self) -> (f64, usize) {
        (self.roll_off, self.samples_per_symbol)
    }

    /// Returns the number of taps required in the output buffer.
    pub fn tap_count(&self) -> usize {
        2 * self.delay + 1
    }

    /// Returns the group delay of one filter in samples.
    pub fn group_delay(&self) -> usize {
        self.delay
    }

    /// Writes the symmetric pulse into the first `tap_count()` entries.
    /// Each coefficient is divided by the square root of the finite pulse's
    /// discrete sum of squares in f64, then rounded to f32.
    /// The output tail is untouched and synthesis does not allocate.
    pub fn write_taps(&self, output: &mut [f32]) -> Result<(), PhyError> {
        let required = self.tap_count();
        let provided = output.len();
        let taps = output
            .get_mut(..required)
            .ok_or(PhyError::BufferTooSmall { required, provided })?;
        let pulse = |offset| {
            rrc_sample(
                offset as f64 / self.samples_per_symbol as f64,
                self.roll_off,
            )
        };
        let half_energy: f64 = (1..=self.delay).map(|offset| pulse(offset).powi(2)).sum();
        let center = pulse(0);
        let norm = (center * center + 2.0 * half_energy).sqrt();
        taps[self.delay] = (center / norm) as f32;
        for offset in 1..=self.delay {
            let tap = (pulse(offset) / norm) as f32;
            taps[self.delay - offset] = tap;
            taps[self.delay + offset] = tap;
        }
        Ok(())
    }
}

fn rrc_sample(t: f64, roll_off: f64) -> f64 {
    use std::f64::consts::PI;

    if t == 0.0 {
        return 1.0 + roll_off * (4.0 / PI - 1.0);
    }
    let x = 4.0 * roll_off * t;
    let angle = PI * t * (1.0 - roll_off);
    if (0.5..=1.5).contains(&x) {
        // Factor out (1 - x) using the sine difference identity.
        let delta = (PI / 4.0) * (x - 1.0);
        let sinc = if delta == 0.0 {
            1.0
        } else {
            delta.sin() / delta
        };
        (angle.sin() / (PI * t) + 2.0 * roll_off * (angle + delta).cos() * sinc) / (1.0 + x)
    } else {
        (angle.sin() + x * (PI * t * (1.0 + roll_off)).cos()) / (PI * t * (1.0 - x * x))
    }
}
