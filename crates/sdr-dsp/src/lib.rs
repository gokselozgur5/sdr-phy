#![forbid(unsafe_code)]

mod block;
mod chain;
mod decimate;
mod delay;
mod fft;
mod fir;
mod interp;
mod iq;
mod nco;
mod power_sum;
mod rational;
mod ring;
mod ring_grant;
mod rrc;
mod vector;

pub use block::{DspBlock, PhyError};
pub use chain::MixerDecimator;
pub use decimate::Decimator;
pub use delay::fir_group_delay;
pub use fft::{Fft, RealSpectrum};
pub use fir::Fir;
pub use interp::Interpolator;
pub use iq::Iq32;
pub use nco::NcoMixer;
pub use power_sum::PowerSum;
pub use rational::RationalResampler;
pub use ring::IqRing;
pub use ring_grant::IqGrant;
pub use rrc::RrcDesign;
pub use vector::{fir_product, FIR_VECTOR_WIDTH, FIR_VECTOR_WIDTH_WIDE};
