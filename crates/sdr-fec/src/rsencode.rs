use sdr_dsp::PhyError;

/// Reed-Solomon codeword length in bytes.
pub const RS_N: usize = 255;

/// Reed-Solomon information length in bytes.
pub const RS_K: usize = 223;

/// Reed-Solomon parity length in bytes. Equals 2E for E = 16.
pub const RS_2T: usize = 32;

/// Reed-Solomon error-correction capability in bytes.
pub const RS_T: usize = 16;

/// CCSDS first consecutive root index. Roots are alpha^(RS_PRIM * (RS_FCR + i)).
pub const RS_FCR: u8 = 112;

/// CCSDS root stepper. Equals 11, so the roots are powers of alpha^11.
pub const RS_PRIM: u8 = 11;

/// CCSDS E=16 generator coefficients G_0 through G_32, low degree first.
pub const RS_CODE_GENERATOR: [u8; 33] = [
    0x01, 0x5B, 0x7F, 0x56, 0x10, 0x1E, 0x0D, 0xEB, 0x61, 0xA5, 0x08, 0x2A, 0x36, 0x56, 0xAB, 0x20,
    0x71, 0x20, 0xAB, 0x56, 0x36, 0x2A, 0x08, 0xA5, 0x61, 0xEB, 0x0D, 0x1E, 0x10, 0x56, 0x7F, 0x5B,
    0x01,
];

/// Encodes one systematic RS(255,223) codeword into a caller-provided buffer.
///
/// `info` must contain exactly 223 bytes. On success the first 223 output
/// bytes equal `info` and the next 32 bytes are the parity suffix. Returns
/// 255. Any unused output suffix remains untouched.
pub fn encode_rs(info: &[u8], output: &mut [u8]) -> Result<usize, PhyError> {
    if info.len() != RS_K {
        return Err(PhyError::InvalidParameter("information length"));
    }
    if output.len() < RS_N {
        return Err(PhyError::BufferTooSmall {
            required: RS_N,
            provided: output.len(),
        });
    }

    output[..RS_K].copy_from_slice(info);
    let mut remainder = [0u8; RS_2T];
    for &byte in info {
        absorb_byte(&mut remainder, byte);
    }
    output[RS_K..RS_N].copy_from_slice(&remainder);
    Ok(RS_N)
}

fn absorb_byte(remainder: &mut [u8; RS_2T], byte: u8) {
    let feedback = byte ^ remainder[0];
    remainder.copy_within(1.., 0);
    remainder[RS_2T - 1] = 0;
    for i in 0..RS_2T {
        remainder[RS_2T - 1 - i] ^= crate::gf_mul(feedback, RS_CODE_GENERATOR[i]);
    }
}

/// Streaming Reed-Solomon parity register for one RS(255,223) information block.
#[derive(Default)]
pub struct RsParityEncoder {
    remainder: [u8; RS_2T],
    filled: usize,
}

impl RsParityEncoder {
    /// Creates a cleared register for a new block.
    pub fn new() -> Self {
        Self::default()
    }

    /// Absorbs the next information bytes into the parity register.
    ///
    /// Success consumes every byte in `info` and returns that count.
    /// An empty slice returns 0 and leaves the register unchanged.
    /// A call that would take the filled count above 223 returns
    /// `InvalidParameter("information length")` and consumes nothing.
    pub fn update(&mut self, info: &[u8]) -> Result<usize, PhyError> {
        let next = self
            .filled
            .checked_add(info.len())
            .ok_or(PhyError::InvalidParameter("information length"))?;
        if next > RS_K {
            return Err(PhyError::InvalidParameter("information length"));
        }
        for &byte in info {
            absorb_byte(&mut self.remainder, byte);
        }
        self.filled = next;
        Ok(info.len())
    }

    /// Writes the 32 parity bytes of a completed 223-byte block.
    ///
    /// Requires exactly 223 absorbed information bytes since the last clear.
    /// Success returns 32. Any unused output suffix remains untouched.
    /// The register stays intact, so a later `finalize` on the same instance
    /// writes the same 32 bytes until `reset`.
    pub fn finalize(&self, output: &mut [u8]) -> Result<usize, PhyError> {
        if self.filled != RS_K {
            return Err(PhyError::InvalidParameter("information length"));
        }
        if output.len() < RS_2T {
            return Err(PhyError::BufferTooSmall {
                required: RS_2T,
                provided: output.len(),
            });
        }
        output[..RS_2T].copy_from_slice(&self.remainder);
        Ok(RS_2T)
    }

    /// Clears the parity register and the filled count.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
