#![forbid(unsafe_code)]

//! Bit-stream whitening and forward error correction for PHY framing.

mod conv;
mod frame;
mod gf;
mod parse;
mod traceback;
mod trellis;
mod whiten;

pub use conv::ConvolutionalEncoder;
pub use frame::encode_frame;
pub use gf::{gf_add, gf_div, gf_inv, gf_mul, GF_FIELD_POLY, GF_PRIMITIVE};
pub use parse::FrameParser;
pub use traceback::decode_terminated;
pub use trellis::{SurvivorRow, ViterbiTrellis, TRELLIS_STATES};
pub use whiten::Whitener;
