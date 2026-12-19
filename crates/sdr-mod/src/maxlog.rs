use sdr_dsp::{Iq32, PhyError};

use crate::{Psk, Qam16};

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

impl Qam16 {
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
        let width = self.bits_per_symbol();
        let count = crate::llr::validate(symbols, noise_var, llrs.len(), width)?;

        let mut levels = [Iq32::default()];
        self.map_bits(&[0, 0, 0, 1], &mut levels)?;
        let outer = f64::from(levels[0].re);
        let inner = f64::from(levels[0].im);
        let midpoint = (outer + inner) * 0.5;
        let variance = f64::from(noise_var);
        let nearest_positive = |sample| if sample > midpoint { outer } else { inner };

        for (symbol, output) in symbols.iter().zip(llrs.chunks_exact_mut(width)) {
            for (sample, bits) in [symbol.re, symbol.im]
                .into_iter()
                .zip(output.as_chunks_mut::<2>().0)
            {
                let sample = f64::from(sample);
                // The other axis cancels. Factor the difference of squared
                // distances to preserve it even for very large samples.
                let llr = |sample: f64, zero: f64, one: f64| {
                    let difference = (zero - one) * (sample - (zero + one) * 0.5);
                    let limit = f64::from(f32::MAX);
                    ((difference / variance).clamp(-limit, limit) as f32) + 0.0
                };
                bits[0] = llr(sample, nearest_positive(sample), -nearest_positive(-sample));
                bits[1] = llr(sample.abs(), outer, inner);
            }
        }
        Ok(count)
    }
}
