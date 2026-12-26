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
