//! Deterministic sources for offline channel simulation.

#![forbid(unsafe_code)]

pub mod fading;
pub mod noise;
pub mod noise_energy;
pub mod phase;
pub mod random;
pub mod snr_est;

mod clock;
pub mod skew;
