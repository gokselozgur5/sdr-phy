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

/// Saved position of a [`SampleSkew`] resampler.
#[derive(Clone)]
pub struct SampleSkewState {
    ppm: i32,
    clock: SampleClock,
    previous: Option<Iq32>,
}

/// A deterministic sample-clock resampler for offline IQ streams.
///
/// Output time starts at the first input sample. Each output advances by
/// `1_000_000 / (1_000_000 + ppm)` input sample periods, so positive ppm
/// produces a faster output clock. Zero ppm copies the input samples exactly.
///
/// Processing emits every output whose time is at or before the last supplied
/// input sample, including that sample if its time aligns exactly. Fractional
/// times use linear interpolation. Pass consecutive, non-overlapping input
/// chunks. An empty input leaves the stream unchanged.
///
/// A short output slice returns [`PhyError::BufferTooSmall`] without consuming
/// input or writing output. On success only the returned prefix is written.
/// Reset restores the initial timing with the same drift.
pub struct SampleSkew {
    ppm: i32,
    clock: SampleClock,
    previous: Option<Iq32>,
}

impl SampleSkew {
    /// Creates a resampler with the given signed drift in parts per million.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::InvalidParameter`] for drift at or below -1,000,000 ppm.
    /// Processing can also return this error if the output count exceeds `usize`.
    pub fn new(ppm: i32) -> Result<Self, PhyError> {
        Ok(Self {
            ppm,
            clock: SampleClock::new(ppm)?,
            previous: None,
        })
    }

    /// Saves the output clock and the previous input sample.
    pub fn checkpoint(&self) -> SampleSkewState {
        SampleSkewState {
            ppm: self.ppm,
            clock: self.clock,
            previous: self.previous,
        }
    }

    /// Continues from a checkpoint of a resampler with the same drift.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::InvalidParameter`] and changes nothing if the drift
    /// differs.
    pub fn restore(&mut self, state: &SampleSkewState) -> Result<(), PhyError> {
        if state.ppm != self.ppm {
            return Err(PhyError::InvalidParameter("checkpoint"));
        }
        self.clock = state.clock;
        self.previous = state.previous;
        Ok(())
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
