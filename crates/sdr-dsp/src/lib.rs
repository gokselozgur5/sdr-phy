#![forbid(unsafe_code)]

mod block;
mod decimate;
mod delay;
mod fir;
mod interp;
mod iq;
mod nco;
mod power_sum;
mod ring;
mod rrc;
mod vector;

pub use block::{DspBlock, PhyError};
pub use decimate::Decimator;
pub use delay::fir_group_delay;
pub use fir::Fir;
pub use interp::Interpolator;
pub use iq::Iq32;
pub use nco::NcoMixer;
pub use power_sum::PowerSum;
pub use ring::IqRing;
pub use rrc::RrcDesign;
pub use vector::{fir_product, FIR_VECTOR_WIDTH, FIR_VECTOR_WIDTH_WIDE};
