#![forbid(unsafe_code)]

//! Bit-stream whitening and forward error correction for PHY framing.

mod conv;
mod frame;
mod gf;
mod interleave;
mod parse;
mod quant;
mod rsencode;
mod rslocate;
mod sparse;
mod trace_ring;
mod traceback;
mod trellis;
mod whiten;

pub use conv::ConvolutionalEncoder;
pub use frame::{encode_frame, PayloadCrc};
pub use gf::{gf_add, gf_div, gf_inv, gf_mul, GF_FIELD_POLY, GF_PRIMITIVE};
pub use interleave::{deinterleave, interleave};
pub use parse::FrameParser;
pub use quant::{quantize_likelihood, quantize_likelihoods, SoftBitQuantizer, SOFT_BIT_SCALE};
pub use rsencode::{
    encode_rs, RsParityEncoder, RS_2T, RS_CODE_GENERATOR, RS_FCR, RS_K, RS_N, RS_PRIM, RS_T,
};
pub use rslocate::{
    rs_correct, rs_correct_erasures, rs_error_locator, rs_error_positions, rs_syndromes,
};
pub use sparse::SparseParity;
pub use trace_ring::StreamingViterbi;
pub use traceback::decode_terminated;
pub use trellis::{SurvivorRow, ViterbiTrellis, TRELLIS_STATES};
pub use whiten::Whitener;
