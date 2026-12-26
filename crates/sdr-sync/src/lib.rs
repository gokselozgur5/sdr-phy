//! Streaming synchronization and gain control for complex baseband samples.

#![forbid(unsafe_code)]

pub mod acquisition;
pub mod ambiguity;
pub mod carrier;
pub mod coarse;
pub mod correlate;
pub mod farrow;
pub mod gain;
pub mod gardner;
pub mod mueller;
pub mod preamble;
