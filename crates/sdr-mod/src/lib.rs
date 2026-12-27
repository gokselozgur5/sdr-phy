#![forbid(unsafe_code)]

mod chirp;
mod evm;
mod llr;
mod maxlog;
mod packing;
mod psk;
mod qam;

pub use chirp::{Chirp, ChirpDemodulator, ChirpPeak};
pub use evm::{EvmReport, RegionEvm};
pub use packing::map_packed_bits;
pub use psk::Psk;
pub use qam::Qam16;

use sdr_dsp::{Iq32, PhyError};

/// Maps unpacked bits to symbols and demaps symbols to soft bits.
pub trait ConstellationMapper {
    /// Returns the number of bits represented by each symbol.
    fn bits_per_symbol(&self) -> usize;
    /// Writes symbols in input order and returns the number written.
    fn map_bits(&self, bits: &[u8], symbols: &mut [Iq32]) -> Result<usize, PhyError>;
    /// Writes exact bit LLRs in mapping order and returns the number written.
    ///
    /// `noise_var` is the AWGN variance per real component. With equal bit
    /// priors, positive LLRs favor zero. Overflow yields signed infinity.
    /// Errors leave the output unchanged.
    fn demap_llr(
        &self,
        symbols: &[Iq32],
        noise_var: f32,
        llrs: &mut [f32],
    ) -> Result<usize, PhyError>;
}

impl ConstellationMapper for Psk {
    fn bits_per_symbol(&self) -> usize {
        Psk::bits_per_symbol(self)
    }

    fn map_bits(&self, bits: &[u8], symbols: &mut [Iq32]) -> Result<usize, PhyError> {
        Psk::map_bits(self, bits, symbols)
    }

    fn demap_llr(
        &self,
        symbols: &[Iq32],
        noise_var: f32,
        llrs: &mut [f32],
    ) -> Result<usize, PhyError> {
        Psk::demap_llr(self, symbols, noise_var, llrs)
    }
}

impl ConstellationMapper for Qam16 {
    fn bits_per_symbol(&self) -> usize {
        Qam16::bits_per_symbol(self)
    }

    fn map_bits(&self, bits: &[u8], symbols: &mut [Iq32]) -> Result<usize, PhyError> {
        Qam16::map_bits(self, bits, symbols)
    }

    fn demap_llr(
        &self,
        symbols: &[Iq32],
        noise_var: f32,
        llrs: &mut [f32],
    ) -> Result<usize, PhyError> {
        Qam16::demap_llr(self, symbols, noise_var, llrs)
    }
}
