use sdr_dsp::{Iq32, PhyError};

/// A stateless Gray-coded 16-QAM mapper with unit average symbol energy.
///
/// The first pair of bits controls I and the second controls Q. On each axis,
/// the first bit selects sign (zero is positive) and the second selects
/// magnitude (zero is outer). The pairs 00, 01, 11, 10 select levels
/// +3, +1, -1, -3 respectively, each divided by the square root of ten.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Qam16;

impl Qam16 {
    /// Returns the number of input bits per symbol.
    pub fn bits_per_symbol(&self) -> usize {
        4
    }

    /// Maps unpacked bits into caller-provided storage and returns the symbol count.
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

        let scale = 10.0_f32.sqrt().recip();
        let axis = |sign, magnitude| {
            (1.0 - 2.0 * f32::from(sign)) * (3.0 - 2.0 * f32::from(magnitude)) * scale
        };
        for (group, symbol) in groups.zip(symbols) {
            *symbol = Iq32 {
                re: axis(group[0], group[1]),
                im: axis(group[2], group[3]),
            };
        }
        Ok(required)
    }
}
