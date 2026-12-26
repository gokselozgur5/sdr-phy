use sdr_dsp::PhyError;

/// Additive whitening with the polynomial x^8 + x^6 + x^5 + x^4 + 1.
///
/// The seed supplies the first eight sequence bits, least significant bit first.
pub struct Whitener {
    state: u8,
}

impl Whitener {
    /// Starts a sequence from a nonzero seed.
    pub fn new(seed: u8) -> Result<Self, PhyError> {
        if seed == 0 {
            return Err(PhyError::InvalidParameter("seed"));
        }
        Ok(Self { state: seed })
    }

    /// Moves the sequence forward by `bits` without consuming payload.
    ///
    /// The sequence repeats every 255 bits, so the cost does not grow with `bits`.
    pub fn advance(&mut self, bits: u64) {
        for _ in 0..bits % 255 {
            self.step();
        }
    }

    fn step(&mut self) {
        let feedback = (self.state & 0x71).count_ones() as u8 & 1;
        self.state = (self.state >> 1) | (feedback << 7);
    }

    /// XORs the first `bit_len` packed bits, least significant bit first.
    ///
    /// Each slice starts at bit zero. Exactly `bit_len` sequence bits are consumed.
    /// Unused high bits in the last byte are copied from the input.
    pub fn apply(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        bit_len: usize,
    ) -> Result<usize, PhyError> {
        let byte_len = bit_len.div_ceil(8);
        if input.len() < byte_len {
            return Err(PhyError::InvalidParameter("bit_len"));
        }
        if output.len() < byte_len {
            return Err(PhyError::BufferTooSmall {
                required: byte_len,
                provided: output.len(),
            });
        }
        output[..byte_len].copy_from_slice(&input[..byte_len]);
        for bit in 0..bit_len {
            output[bit / 8] ^= (self.state & 1) << (bit % 8);
            self.step();
        }
        Ok(bit_len)
    }
}
