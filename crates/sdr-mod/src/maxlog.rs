use sdr_dsp::{Iq32, PhyError};

use crate::Psk;

impl Psk {
    /// Writes max-log bit LLRs in mapping order and returns the number written.
    ///
    /// The noise variance must be finite and positive, per real component.
    /// Positive LLRs favor zero. Ties yield positive zero and overflow saturates
    /// at the signed finite limits of `f32`. Errors leave the output unchanged.
    pub fn demap_maxlog(
        &self,
        symbols: &[Iq32],
        noise_var: f32,
        llrs: &mut [f32],
    ) -> Result<usize, PhyError> {
        // Each PSK bit has one candidate per partition on its own axis, so
        // the exact LLR already equals the max-log difference.
        let count = self.demap_llr(symbols, noise_var, llrs)?;
        for llr in &mut llrs[..count] {
            *llr = llr.clamp(-f32::MAX, f32::MAX) + 0.0;
        }
        Ok(count)
    }
}
