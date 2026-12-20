#![forbid(unsafe_code)]

mod block;
mod decimate;
mod fir;
mod interp;
mod iq;
mod nco;
mod ring;
mod rrc;
mod vector;

pub use block::{DspBlock, PhyError};
pub use decimate::Decimator;
pub use fir::Fir;
pub use interp::Interpolator;
pub use iq::Iq32;
pub use nco::NcoMixer;
pub use ring::IqRing;
pub use rrc::RrcDesign;
pub use vector::{fir_product, FIR_VECTOR_WIDTH, FIR_VECTOR_WIDTH_WIDE};
