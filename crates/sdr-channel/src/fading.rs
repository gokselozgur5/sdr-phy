use crate::random::RandomSource;
use sdr_dsp::Iq32;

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
