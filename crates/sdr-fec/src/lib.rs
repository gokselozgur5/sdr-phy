#![forbid(unsafe_code)]

//! Bit-stream whitening and forward error correction for PHY framing.

mod conv;
mod whiten;

pub use conv::ConvolutionalEncoder;
pub use whiten::Whitener;
