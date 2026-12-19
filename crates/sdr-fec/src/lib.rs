#![forbid(unsafe_code)]

//! Bit-stream whitening and forward error correction for PHY framing.

mod conv;
mod frame;
mod trellis;
mod whiten;

pub use conv::ConvolutionalEncoder;
pub use frame::encode_frame;
pub use trellis::{SurvivorRow, ViterbiTrellis, TRELLIS_STATES};
pub use whiten::Whitener;
