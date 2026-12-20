//! Deterministic sources for offline channel simulation.

#![forbid(unsafe_code)]

pub mod fading;
pub mod noise;
pub mod random;

mod clock;
pub mod skew;
