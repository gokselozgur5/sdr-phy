#![forbid(unsafe_code)]

//! Bit-stream whitening for PHY framing.

mod whiten;

pub use whiten::Whitener;
