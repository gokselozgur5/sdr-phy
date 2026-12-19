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

    /// Writes exact bit LLRs in mapping order and returns the number written.
    ///
    /// `noise_var` is the AWGN variance per real component. With equal bit
    /// priors, positive LLRs favor zero. Overflow yields signed infinity.
    /// Errors leave the output unchanged.
    pub fn demap_llr(
        &self,
        symbols: &[Iq32],
        noise_var: f32,
        llrs: &mut [f32],
    ) -> Result<usize, PhyError> {
        let width = self.bits_per_symbol();
        let count = crate::llr::validate(symbols, noise_var, llrs.len(), width)?;
        let scale = qam_scale();
        let outer = f64::from(axis(0, 0, scale));
        let inner = f64::from(axis(0, 1, scale));
        let variance = f64::from(noise_var);
        for (symbol, output) in symbols.iter().zip(llrs.chunks_exact_mut(width)) {
            for (sample, bits) in [symbol.re, symbol.im]
                .into_iter()
                .zip(output.as_chunks_mut::<2>().0)
            {
                let sample = f64::from(sample);
                // The other axis cancels for each bit. Factor the difference of
                // squares before evaluating it to avoid a common sample offset.
                let delta = |a, b| (a - b) * (sample - (a + b) * 0.5) / variance;
                bits[0] = pair_llr([outer, inner], [-outer, -inner], delta);
                bits[1] = pair_llr([outer, -outer], [inner, -inner], delta);
            }
        }
        Ok(count)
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
        crate::llr::check_capacity(required, symbols.len())?;

        let scale = qam_scale();
        for (group, symbol) in groups.zip(symbols) {
            *symbol = Iq32 {
                re: axis(group[0], group[1], scale),
                im: axis(group[2], group[3], scale),
            };
        }
        Ok(required)
    }
}

fn qam_scale() -> f32 {
    10.0_f32.sqrt().recip()
}

fn axis(sign: u8, magnitude: u8, scale: f32) -> f32 {
    (1.0 - 2.0 * f32::from(sign)) * (3.0 - 2.0 * f32::from(magnitude)) * scale
}

fn pair_llr(zero: [f64; 2], one: [f64; 2], delta: impl Fn(f64, f64) -> f64) -> f32 {
    let summarize = |[a, b]: [f64; 2]| {
        let gap = delta(a, b);
        let peak = if gap >= 0.0 { a } else { b };
        // Log of the mean relative to the peak. exp_m1 preserves small gaps.
        let correction = (0.5 * (-gap.abs()).exp_m1()).ln_1p();
        (peak, correction)
    };
    let (zero_peak, zero_correction) = summarize(zero);
    let (one_peak, one_correction) = summarize(one);
    (delta(zero_peak, one_peak) + (zero_correction - one_correction)) as f32
}
