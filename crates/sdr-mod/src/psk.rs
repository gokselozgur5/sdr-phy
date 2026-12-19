use core::f32::consts::FRAC_1_SQRT_2;
use sdr_dsp::{Iq32, PhyError};

/// A stateless, unit-power phase-shift keying mapper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Psk {
    /// One bit controls I, with Q zero.
    Bpsk,
    /// The first bit controls I and the second controls Q.
    Qpsk,
}

impl Psk {
    /// Returns the number of input bits per symbol.
    pub fn bits_per_symbol(&self) -> usize {
        match self {
            Self::Bpsk => 1,
            Self::Qpsk => 2,
        }
    }

    /// Maps unpacked bits into caller-provided storage and returns the symbol count.
    ///
    /// A zero bit selects positive polarity and a one selects negative polarity.
    /// Errors leave the entire output unchanged, so callers can retry the same input.
    pub fn map_bits(&self, bits: &[u8], symbols: &mut [Iq32]) -> Result<usize, PhyError> {
        let groups = bits.chunks_exact(self.bits_per_symbol());
        if !groups.remainder().is_empty() {
            return Err(PhyError::InvalidParameter("incomplete bit group"));
        }
        if bits.iter().any(|&bit| bit > 1) {
            return Err(PhyError::InvalidParameter("bits"));
        }
        let required = groups.len();
        if symbols.len() < required {
            return Err(PhyError::BufferTooSmall {
                required,
                provided: symbols.len(),
            });
        }

        let polarity = |bit| 1.0 - 2.0 * f32::from(bit);
        for (group, symbol) in groups.zip(symbols) {
            let i = polarity(group[0]);
            let (re, im) = match self {
                Self::Bpsk => (i, 0.0),
                Self::Qpsk => (i * FRAC_1_SQRT_2, polarity(group[1]) * FRAC_1_SQRT_2),
            };
            *symbol = Iq32 { re, im };
        }
        Ok(required)
    }
}
