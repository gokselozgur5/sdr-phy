//! Allocation-free OFDM cyclic prefix framing and subcarrier mapping.

#![forbid(unsafe_code)]

use sdr_dsp::PhyError;

mod bins;
mod phase;
mod pilots;
pub use bins::ResourceMap;
pub use phase::PhaseTracker;
pub use pilots::{equalize, estimate_pilots, Equalizer};

const BAD_LENGTH: PhyError = PhyError::InvalidParameter("cyclic prefix length");

/// Cyclic prefix framing of symbols, with lengths in samples per symbol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CyclicPrefix {
    useful: usize,
    framed: usize,
}

impl CyclicPrefix {
    /// `useful` must be non-zero, `prefix` must not exceed `useful`, and their
    /// sum must fit in `usize`. Returns [`PhyError::InvalidParameter`] otherwise.
    pub fn new(useful: usize, prefix: usize) -> Result<Self, PhyError> {
        if useful == 0 || prefix > useful {
            return Err(BAD_LENGTH);
        }
        let framed = useful.checked_add(prefix).ok_or(BAD_LENGTH)?;
        Ok(Self { useful, framed })
    }

    /// Frame complete symbols. On error the output remains unchanged.
    pub fn insert<T: Copy>(&self, input: &[T], output: &mut [T]) -> Result<usize, PhyError> {
        let len = output_len(input.len(), output.len(), self.useful, self.framed)?;
        let prefix = self.framed - self.useful;
        for (symbol, block) in input
            .chunks_exact(self.useful)
            .zip(output[..len].chunks_exact_mut(self.framed))
        {
            block[..prefix].copy_from_slice(&symbol[self.useful - prefix..]);
            block[prefix..].copy_from_slice(symbol);
        }
        Ok(len)
    }

    /// Recover complete symbols. On error the output remains unchanged.
    pub fn remove<T: Copy>(&self, input: &[T], output: &mut [T]) -> Result<usize, PhyError> {
        self.remove_early(0, input, output)
    }

    /// Recover symbols from a window that starts `advance` samples early, inside
    /// the prefix. Each symbol is then circularly delayed by `advance`, so bin
    /// `k` of an `n`-sample symbol is multiplied by `exp(-j*2*pi*k*advance/n)`.
    ///
    /// Returns [`PhyError::InvalidParameter`] if `advance` exceeds the prefix.
    /// On error the output remains unchanged.
    pub fn remove_early<T: Copy>(
        &self,
        advance: usize,
        input: &[T],
        output: &mut [T],
    ) -> Result<usize, PhyError> {
        let prefix = self.framed - self.useful;
        let start = prefix
            .checked_sub(advance)
            .ok_or(PhyError::InvalidParameter("cyclic prefix advance"))?;
        let len = output_len(input.len(), output.len(), self.framed, self.useful)?;
        for (block, symbol) in input
            .chunks_exact(self.framed)
            .zip(output[..len].chunks_exact_mut(self.useful))
        {
            symbol.copy_from_slice(&block[start..start + self.useful]);
        }
        Ok(len)
    }
}

fn output_len(input: usize, capacity: usize, from: usize, to: usize) -> Result<usize, PhyError> {
    if !input.is_multiple_of(from) {
        return Err(PhyError::InvalidParameter("incomplete block"));
    }
    let blocks = input / from;
    if blocks > capacity / to {
        return Err(PhyError::BufferTooSmall {
            required: blocks.saturating_mul(to),
            provided: capacity,
        });
    }
    Ok(blocks * to)
}
