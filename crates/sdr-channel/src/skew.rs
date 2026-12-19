use crate::clock::SampleClock;
use sdr_dsp::{DspBlock, Iq32, PhyError};

fn interpolate(anchor: Iq32, samples: &[Iq32], (whole, fraction): (usize, f64)) -> Iq32 {
    let left = if whole == 0 {
        anchor
    } else {
        samples[whole - 1]
    };
    if fraction == 0.0 {
        return left;
    }
    let right = samples[whole];
    let lerp = |a: f32, b: f32| (f64::from(a) + fraction * (f64::from(b) - f64::from(a))) as f32;
    Iq32 {
        re: lerp(left.re, right.re),
        im: lerp(left.im, right.im),
    }
}

/// A deterministic sample-clock resampler for offline IQ streams.
pub struct SampleSkew {
    clock: SampleClock,
    previous: Option<Iq32>,
}

impl SampleSkew {
    pub fn new(ppm: i32) -> Result<Self, PhyError> {
        Ok(Self {
            clock: SampleClock::new(ppm)?,
            previous: None,
        })
    }
}

impl DspBlock for SampleSkew {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        let Some((&first, rest)) = input.split_first() else {
            return Ok(0);
        };
        let (anchor, samples) = self.previous.map_or((first, rest), |last| (last, input));
        let (required, next_clock) = self.clock.plan(samples.len())?;
        let provided = output.len();
        let output = output
            .get_mut(..required)
            .ok_or(PhyError::BufferTooSmall { required, provided })?;
        for (index, sample) in output.iter_mut().enumerate() {
            *sample = interpolate(anchor, samples, self.clock.position(index));
        }
        self.previous = input.last().copied();
        self.clock = next_clock;
        Ok(required)
    }

    fn reset(&mut self) {
        self.clock.reset();
        self.previous = None;
    }
}
