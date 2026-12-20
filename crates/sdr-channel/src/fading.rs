use crate::random::RandomSource;
use sdr_dsp::{Iq32, PhyError};

/// One integer-delay multipath component with configured average power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayedPath {
    pub delay: usize,
    pub power: f32,
}

/// Quasi-static Rician and Rayleigh tapped-delay channel.
///
/// The first path is Rician with the given K-factor. Later paths are Rayleigh.
/// K is the line-of-sight to scatter power ratio. Infinite K is the direct-path
/// limit: the first gain is real `sqrt(power)` and later paths stay Rayleigh.
pub struct RicianChannel {
    seed: u64,
    k_factor: f32,
    paths: Box<[DelayedPath]>,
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
        if paths.is_empty() {
            return Err(PhyError::InvalidParameter("paths"));
        }
        if k_factor != f32::INFINITY && (!k_factor.is_finite() || k_factor < 0.0) {
            return Err(PhyError::InvalidParameter("k factor"));
        }
        for (index, path) in paths.iter().enumerate() {
            if !path.power.is_finite() || path.power < 0.0 {
                return Err(PhyError::InvalidParameter("path power"));
            }
            if paths[..index].iter().any(|prior| prior.delay == path.delay) {
                return Err(PhyError::InvalidParameter("path delay"));
            }
        }
        let max_delay = paths.iter().map(|path| path.delay).max().unwrap_or(0);
        let history_len = max_delay
            .checked_add(1)
            .ok_or(PhyError::InvalidParameter("path delay"))?;
        Ok(Self {
            seed,
            k_factor,
            paths: paths.into(),
            gains: vec![Iq32::default(); paths.len()].into_boxed_slice(),
            history: vec![Iq32::default(); history_len].into_boxed_slice(),
            newest: 0,
            rng: RandomSource::new(seed),
        })
    }
}
