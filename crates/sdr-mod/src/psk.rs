use sdr_dsp::{Iq32, PhyError};

/// A stateless, unit-power phase-shift keying mapper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Psk {
    Bpsk,
}

impl Psk {
    /// Maps unpacked bits into caller-provided storage and returns the symbol count.
    /// On error, the output is unchanged.
    pub fn map_bits(self, bits: &[u8], symbols: &mut [Iq32]) -> Result<usize, PhyError> {
        if bits.iter().any(|&bit| bit > 1) {
            return Err(PhyError::InvalidParameter("bits"));
        }
        if symbols.len() < bits.len() {
            return Err(PhyError::BufferTooSmall {
                required: bits.len(),
                provided: symbols.len(),
            });
        }
        for (&bit, symbol) in bits.iter().zip(symbols) {
            let re = 1.0 - 2.0 * f32::from(bit);
            *symbol = Iq32 { re, im: 0.0 };
        }
        Ok(bits.len())
    }
}
