use crate::random::RandomSource;
use sdr_dsp::{DspBlock, Iq32, PhyError};
use std::f64::consts::TAU;

fn open_unit(word: u64) -> f64 {
    ((word >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
}

fn gaussian_pair(rng: &mut RandomSource) -> (f64, f64) {
    let radius = (-2.0 * open_unit(rng.next_u64()).ln()).sqrt();
    let (sin, cos) = (TAU * open_unit(rng.next_u64())).sin_cos();
    (radius * cos, radius * sin)
}

fn draw_gain(rng: &mut RandomSource, k_factor: f32, power: f32) -> Iq32 {
    let power = f64::from(power);
    if k_factor.is_infinite() {
        return Iq32 {
            re: power.sqrt() as f32,
            im: 0.0,
        };
    }
    let k = f64::from(k_factor);
    let los = (power * k / (k + 1.0)).sqrt();
    let scale = (0.5 * power / (k + 1.0)).sqrt();
    let (scatter_i, scatter_q) = gaussian_pair(rng);
    Iq32 {
        re: (los + scale * scatter_i) as f32,
        im: (scale * scatter_q) as f32,
    }
}

fn draw_gains(rng: &mut RandomSource, k_factor: f32, paths: &[FractionalPath]) -> Box<[Iq32]> {
    paths
        .iter()
        .enumerate()
        .map(|(i, p)| draw_gain(rng, if i == 0 { k_factor } else { 0.0 }, p.power))
        .collect()
}

/// One integer-delay multipath component with configured average power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayedPath {
    pub delay: usize,
    pub power: f32,
}

/// One multipath component delayed by `delay + fraction` samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FractionalPath {
    pub delay: usize,
    pub fraction: f32,
    pub power: f32,
}

/// Saved delay line of a [`RicianChannel`].
#[derive(Clone)]
pub struct RicianChannelState {
    seed: u64,
    k_factor: f32,
    paths: Box<[FractionalPath]>,
    history: Box<[Iq32]>,
    newest: usize,
}

/// Quasi-static Rician and Rayleigh tapped-delay channel.
///
/// The first path is Rician with the given K-factor. Later paths are Rayleigh.
/// K is the line-of-sight to scatter power ratio. Infinite K is the direct-path
/// limit: the first gain is real `sqrt(power)` and later paths stay Rayleigh.
pub struct RicianChannel {
    seed: u64,
    k_factor: f32,
    paths: Box<[FractionalPath]>,
    gains: Box<[Iq32]>,
    history: Box<[Iq32]>,
    newest: usize,
    rng: RandomSource,
}

impl RicianChannel {
    /// Builds a seeded channel from a finite path list.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::InvalidParameter`] for an empty list, a negative or
    /// non-finite K-factor other than infinity, a negative or non-finite path
    /// power, or a repeated delay.
    pub fn new(seed: u64, k_factor: f32, paths: &[DelayedPath]) -> Result<Self, PhyError> {
        let paths: Vec<_> = paths
            .iter()
            .map(|path| FractionalPath {
                delay: path.delay,
                fraction: 0.0,
                power: path.power,
            })
            .collect();
        Self::new_fractional(seed, k_factor, &paths)
    }

    /// Builds a seeded channel with linear interpolation between adjacent samples.
    ///
    /// # Errors
    ///
    /// Uses the errors of [Self::new] and rejects fractions outside `[0, 1)`.
    pub fn new_fractional(
        seed: u64,
        k_factor: f32,
        paths: &[FractionalPath],
    ) -> Result<Self, PhyError> {
        if paths.is_empty() {
            return Err(PhyError::InvalidParameter("paths"));
        }
        if k_factor != f32::INFINITY && (!k_factor.is_finite() || k_factor < 0.0) {
            return Err(PhyError::InvalidParameter("k factor"));
        }
        let mut history_len = 1;
        for (index, path) in paths.iter().enumerate() {
            if !path.power.is_finite() || path.power < 0.0 {
                return Err(PhyError::InvalidParameter("path power"));
            }
            if !(0.0..1.0).contains(&path.fraction)
                || paths[..index]
                    .iter()
                    .any(|prior| prior.delay == path.delay && prior.fraction == path.fraction)
            {
                return Err(PhyError::InvalidParameter("path delay"));
            }
            let samples = path
                .delay
                .checked_add(if path.fraction == 0.0 { 1 } else { 2 })
                .filter(|&len| len <= isize::MAX as usize / std::mem::size_of::<Iq32>())
                .ok_or(PhyError::InvalidParameter("path delay"))?;
            history_len = history_len.max(samples);
        }
        let mut rng = RandomSource::new(seed);
        let gains = draw_gains(&mut rng, k_factor, paths);
        Ok(Self {
            seed,
            k_factor,
            paths: paths.into(),
            gains,
            history: vec![Iq32::default(); history_len].into_boxed_slice(),
            newest: 0,
            rng,
        })
    }

    /// Returns the current complex gain of each configured path.
    pub fn gains(&self) -> &[Iq32] {
        &self.gains
    }

    /// Saves the delayed samples; gains follow from the settings.
    pub fn checkpoint(&self) -> RicianChannelState {
        RicianChannelState {
            seed: self.seed,
            k_factor: self.k_factor,
            paths: self.paths.clone(),
            history: self.history.clone(),
            newest: self.newest,
        }
    }

    /// Continues from a checkpoint of a channel with the same settings.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::InvalidParameter`] and changes nothing if the seed,
    /// K-factor or paths differ.
    pub fn restore(&mut self, state: &RicianChannelState) -> Result<(), PhyError> {
        if (state.seed, state.k_factor, &state.paths) != (self.seed, self.k_factor, &self.paths) {
            return Err(PhyError::InvalidParameter("checkpoint"));
        }
        self.history.copy_from_slice(&state.history);
        self.newest = state.newest;
        Ok(())
    }

    /// Restarts the seed, redraws the same gains and clears delayed samples.
    pub fn reset(&mut self) {
        self.rng = RandomSource::new(self.seed);
        self.gains = draw_gains(&mut self.rng, self.k_factor, &self.paths);
        self.history.fill(Iq32::default());
        self.newest = 0;
    }
}

impl DspBlock for RicianChannel {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        let required = input.len();
        let provided = output.len();
        let output = output
            .get_mut(..required)
            .ok_or(PhyError::BufferTooSmall { required, provided })?;
        let len = self.history.len();
        for (&sample, faded) in input.iter().zip(output.iter_mut()) {
            self.newest = (self.newest + len - 1) % len;
            self.history[self.newest] = sample;
            let mut acc = Iq32::default();
            for (path, gain) in self.paths.iter().zip(self.gains.iter()) {
                let index = (self.newest + path.delay) % len;
                let mut delayed = self.history[index];
                if path.fraction != 0.0 {
                    let older = self.history[(index + 1) % len];
                    let weight = path.fraction;
                    delayed = Iq32 {
                        re: (1.0 - weight) * delayed.re + weight * older.re,
                        im: (1.0 - weight) * delayed.im + weight * older.im,
                    };
                }
                acc = acc + *gain * delayed;
            }
            *faded = acc;
        }
        Ok(required)
    }

    fn reset(&mut self) {
        RicianChannel::reset(self);
    }
}
