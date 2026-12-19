#![forbid(unsafe_code)]

//! Bit-stream whitening and forward error correction for PHY framing.

mod conv;
mod frame;
mod whiten;

pub use conv::ConvolutionalEncoder;
pub use frame::encode_frame;
pub use whiten::Whitener;
