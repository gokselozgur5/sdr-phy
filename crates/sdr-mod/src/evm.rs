use crate::Qam16;
use sdr_dsp::{Iq32, PhyError};

/// Decision-directed error of the symbols sliced into one constellation region.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RegionEvm {
    /// Number of symbols whose nearest point lies in the region.
    pub symbols: usize,
    /// Sum of squared distances to the nearest points.
    pub error_energy: f64,
    /// RMS error amplitude over the RMS constellation amplitude, if not empty.
    pub evm: Option<f64>,
}

/// Caller-owned result of [`Qam16::measure_evm`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EvmReport {
    /// The four points with the smallest amplitude.
    pub inner: RegionEvm,
    /// The eight points with one outer coordinate.
    pub edge: RegionEvm,
    /// The four points with the largest amplitude.
    pub corner: RegionEvm,
    /// All symbols, accumulated independently of the regions.
    pub total: RegionEvm,
}

impl Qam16 {
    /// Measures EVM against each symbol's nearest point and returns the count.
    ///
    /// Every EVM is an amplitude ratio referred to the mean constellation
    /// power, which is one, never to the power of the decided point. A sample
    /// on a decision boundary counts toward the smaller amplitude. Empty input
    /// gives zero counts and `None` values. A non-finite symbol is an error and
    /// leaves the report unchanged.
    pub fn measure_evm(&self, symbols: &[Iq32], report: &mut EvmReport) -> Result<usize, PhyError> {
        if !symbols.iter().all(|s| s.re.is_finite() && s.im.is_finite()) {
            return Err(PhyError::InvalidParameter("symbols"));
        }
        // The first inner and outer points give the two levels of the grid.
        let mut levels = [Iq32::default(); 2];
        self.map_bits(&[0, 1, 0, 1, 0, 0, 0, 0], &mut levels)?;
        let [inner, outer] = levels.map(|point| f64::from(point.re));
        let boundary = 0.5 * (inner + outer);

        let mut next = EvmReport::default();
        for symbol in symbols {
            let (mut error, mut outer_axes) = (0.0, 0);
            for sample in [f64::from(symbol.re), f64::from(symbol.im)] {
                let is_outer = sample.abs() > boundary;
                let level = if is_outer { outer } else { inner };
                error += (sample.abs() - level).powi(2);
                outer_axes += usize::from(is_outer);
            }
            let region = match outer_axes {
                0 => &mut next.inner,
                1 => &mut next.edge,
                _ => &mut next.corner,
            };
            for stats in [region, &mut next.total] {
                stats.symbols += 1;
                stats.error_energy += error;
            }
        }
        for stats in [
            &mut next.inner,
            &mut next.edge,
            &mut next.corner,
            &mut next.total,
        ] {
            let mean = || (stats.error_energy / stats.symbols as f64).sqrt();
            stats.evm = (stats.symbols > 0).then(mean);
        }
        *report = next;
        Ok(symbols.len())
    }
}
