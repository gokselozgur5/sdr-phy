use std::ops::RangeInclusive;

use sdr_dsp::PhyError;

/// Maps FFT output to signed baseband frequencies in display order.
pub struct SpectralAxis {
    len: usize,
    sample_rate_hz: f64,
}

impl SpectralAxis {
    /// Accepts any nonempty transform length and a positive, finite sample rate.
    pub fn new(len: usize, sample_rate_hz: f64) -> Result<Self, PhyError> {
        if len == 0 {
            return Err(PhyError::InvalidParameter("length"));
        }
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(PhyError::InvalidParameter("sample_rate_hz"));
        }
        Ok(Self {
            len,
            sample_rate_hz,
        })
    }

    /// Reports the full sampled bandwidth, including when the view is zoomed.
    pub fn sampled_bandwidth_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    /// Yields (native FFT index, frequency in Hz) from negative to positive.
    pub fn bins(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        let center = self.len / 2;
        (self.len - center..self.len)
            .chain(0..self.len - center)
            .enumerate()
            .map(move |(index, native_index)| {
                let offset = (index as f64 - center as f64) / self.len as f64;
                (native_index, offset * self.sample_rate_hz)
            })
    }

    /// Selects display bins in an inclusive zoom range without rescaling them.
    pub fn visible_bins(
        &self,
        range: RangeInclusive<f64>,
    ) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.bins().filter(move |&(_, hz)| range.contains(&hz))
    }
}
