//! Allocation-free OFDM cyclic prefix framing and subcarrier mapping.

#![forbid(unsafe_code)]

use sdr_dsp::{Iq32, PhyError};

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
    /// The caller removes this ramp from the FFT output, with
    /// [`CyclicPrefix::remove_early_ramp`], before reading the pilot bins for
    /// [`estimate_pilots`]: [`equalize`] cannot interpolate across it.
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

    /// Multiply bin `b` of each symbol of `useful` bins by
    /// `exp(j*2*pi*b*advance/useful)`, undoing the ramp of
    /// [`CyclicPrefix::remove_early`]. With subcarrier `k` in bin
    /// `k + useful / 2`, a factor common to all bins remains, `(-1)^advance` for
    /// even `useful`, which the pilot estimate absorbs.
    ///
    /// Returns [`PhyError::InvalidParameter`] if `advance` exceeds the prefix or
    /// the last symbol is partial. On error the bins remain unchanged.
    pub fn remove_early_ramp(&self, advance: usize, bins: &mut [Iq32]) -> Result<(), PhyError> {
        if advance > self.framed - self.useful {
            return Err(PhyError::InvalidParameter("cyclic prefix advance"));
        }
        if !bins.len().is_multiple_of(self.useful) {
            return Err(PhyError::InvalidParameter("incomplete block"));
        }
        for symbol in bins.chunks_exact_mut(self.useful) {
            let mut index = 0;
            for bin in symbol {
                let angle = std::f64::consts::TAU * index as f64 / self.useful as f64;
                let (sin, cos) = angle.sin_cos();
                let (re, im) = (f64::from(bin.re), f64::from(bin.im));
                bin.re = (re * cos - im * sin) as f32;
                bin.im = (re * sin + im * cos) as f32;
                index = (index + advance) % self.useful;
            }
        }
        Ok(())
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
