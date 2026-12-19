use sdr_dsp::PhyError;

pub(crate) const TERMINATION_BITS: usize = 6;

/// Streaming rate-1/2, constraint-length-seven convolutional encoder.
///
/// Input bytes are consumed in slice order, one binary bit per byte. The
/// seven bits of each octal generator map from most to least significant
/// to delays zero through six. The current input bit is delay zero (bit 6).
/// Octal 171 XORs delays 0, 1, 2, 3, and 6. Octal 133 XORs delays 0, 2, 3,
/// 5, and 6.
#[derive(Default)]
pub struct ConvolutionalEncoder {
    history: u8,
}

impl ConvolutionalEncoder {
    /// Creates an encoder with zero history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes two binary bytes per input bit, in generator order 171 then 133.
    ///
    /// Returns the number of output bytes written. Success preserves history
    /// for the next call and leaves any unused output bytes untouched.
    /// Errors leave both history and output untouched.
    pub fn encode(&mut self, input: &[u8], output: &mut [u8]) -> Result<usize, PhyError> {
        let required = input
            .len()
            .checked_mul(2)
            .ok_or(PhyError::InvalidParameter("input length"))?;
        if input.iter().any(|&bit| bit > 1) {
            return Err(PhyError::InvalidParameter("input bit"));
        }
        check_output_len(required, output.len())?;
        let (pairs, _) = output[..required].as_chunks_mut::<2>();
        for (&bit, pair) in input.iter().zip(pairs) {
            self.history = (self.history >> 1) | (bit << 6);
            *pair = generator_bits(self.history);
        }
        Ok(required)
    }

    /// Encodes six zero bits to terminate the stream and clear its history.
    ///
    /// Returns 12 on success. A short buffer leaves history and output untouched.
    pub fn terminate(&mut self, output: &mut [u8]) -> Result<usize, PhyError> {
        self.encode(&[0; TERMINATION_BITS], output)
    }

    /// Clears history without emitting any bits.
    pub fn reset(&mut self) {
        self.history = 0;
    }
}

pub(crate) fn generator_bits(register: u8) -> [u8; 2] {
    [0o171, 0o133].map(|generator| ((register & generator).count_ones() % 2) as u8)
}

pub(crate) fn check_output_len(required: usize, provided: usize) -> Result<(), PhyError> {
    if provided < required {
        return Err(PhyError::BufferTooSmall { required, provided });
    }
    Ok(())
}
