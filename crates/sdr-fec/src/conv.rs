use sdr_dsp::PhyError;

/// Streaming rate-1/2, constraint-length-seven convolutional encoder.
///
/// Input bytes are consumed in slice order, one binary bit per byte. For input
/// bit `u[t]`, the 171 output XORs delays 0, 3, 4, 5, and 6. The 133 output
/// XORs delays 0, 1, 3, 4, and 6. Delay zero is `u[t]`.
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
        if output.len() < required {
            return Err(PhyError::BufferTooSmall {
                required,
                provided: output.len(),
            });
        }
        let (pairs, _) = output[..required].as_chunks_mut::<2>();
        for (&bit, pair) in input.iter().zip(pairs) {
            self.history = ((self.history << 1) | bit) & 0x7f;
            pair[0] = ((self.history & 0o171).count_ones() % 2) as u8;
            pair[1] = ((self.history & 0o133).count_ones() % 2) as u8;
        }
        Ok(required)
    }

    /// Encodes six zero bits to terminate the stream and clear its history.
    ///
    /// Returns 12 on success. A short buffer leaves history and output untouched.
    pub fn terminate(&mut self, output: &mut [u8]) -> Result<usize, PhyError> {
        self.encode(&[0; 6], output)
    }

    /// Clears history without emitting any bits.
    pub fn reset(&mut self) {
        self.history = 0;
    }
}
