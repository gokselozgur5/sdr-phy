use crate::output_len;
use sdr_dsp::{Iq32, PhyError};

const BAD_MAP: PhyError = PhyError::InvalidParameter("subcarrier map");

/// Data and comb pilot positions within the FFT bins of one OFDM symbol.
///
/// Bins named by neither list, such as DC and the guard bands, stay unused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResourceMap<'a> {
    fft_len: usize,
    data: &'a [usize],
    pilots: &'a [usize],
}

impl<'a> ResourceMap<'a> {
    /// Every bin must be below `fft_len` and listed once. `data` cannot be empty.
    pub fn new(fft_len: usize, data: &'a [usize], pilots: &'a [usize]) -> Result<Self, PhyError> {
        let bins = || data.iter().chain(pilots);
        let invalid = |(i, &bin)| bin >= fft_len || bins().take(i).any(|&seen| seen == bin);
        if data.is_empty() || bins().enumerate().any(invalid) {
            return Err(BAD_MAP);
        }
        Ok(Self {
            fft_len,
            data,
            pilots,
        })
    }

    pub(crate) fn fft_len(&self) -> usize {
        self.fft_len
    }

    pub(crate) fn data(&self) -> &[usize] {
        self.data
    }

    pub(crate) fn pilots(&self) -> &[usize] {
        self.pilots
    }

    /// Scatter complete symbols into bins, zeroing unused bins with `T::default()`.
    ///
    /// Returns the number of bins written. On error the output remains unchanged.
    pub fn map<T: Copy + Default>(
        &self,
        data: &[T],
        pilots: &[T],
        output: &mut [T],
    ) -> Result<usize, PhyError> {
        let len = output_len(data.len(), output.len(), self.data.len(), self.fft_len)?;
        let symbols = data.len() / self.data.len();
        if symbols.checked_mul(self.pilots.len()) != Some(pilots.len()) {
            return Err(PhyError::InvalidParameter("pilot count"));
        }
        for (index, symbol) in output[..len].chunks_exact_mut(self.fft_len).enumerate() {
            symbol.fill(T::default());
            for (&bin, &value) in self.data.iter().zip(&data[index * self.data.len()..]) {
                symbol[bin] = value;
            }
            for (&bin, &value) in self.pilots.iter().zip(&pilots[index * self.pilots.len()..]) {
                symbol[bin] = value;
            }
        }
        Ok(len)
    }

    /// Gather data and pilot values from complete symbols of FFT bins.
    ///
    /// Returns the number of symbols. On error both outputs remain unchanged.
    pub fn demap<T: Copy>(
        &self,
        bins: &[T],
        data: &mut [T],
        pilots: &mut [T],
    ) -> Result<usize, PhyError> {
        output_len(bins.len(), data.len(), self.fft_len, self.data.len())?;
        let symbols = bins.len() / self.fft_len;
        // Cannot overflow: there are no more pilot bins than FFT bins.
        let required = symbols * self.pilots.len();
        if required > pilots.len() {
            return Err(PhyError::BufferTooSmall {
                required,
                provided: pilots.len(),
            });
        }
        for (index, symbol) in bins.chunks_exact(self.fft_len).enumerate() {
            let values = data[index * self.data.len()..].iter_mut();
            for (&bin, value) in self.data.iter().zip(values) {
                *value = symbol[bin];
            }
            let values = pilots[index * self.pilots.len()..].iter_mut();
            for (&bin, value) in self.pilots.iter().zip(values) {
                *value = symbol[bin];
            }
        }
        Ok(symbols)
    }

    /// Estimate noise from the bins listed in neither `data` nor `pilots`.
    ///
    /// Returns the mean of `re^2 + im^2` over those bins across all symbols:
    /// total complex noise power per bin, not the power of each component.
    ///
    /// Returns [`PhyError::InvalidParameter`] if `bins` is empty or ends in an
    /// incomplete symbol, if the map leaves no bin unused, or if the estimate
    /// is not finite as an `f32`.
    pub fn noise_variance(&self, bins: &[Iq32]) -> Result<f32, PhyError> {
        if bins.is_empty() || !bins.len().is_multiple_of(self.fft_len) {
            return Err(PhyError::InvalidParameter("incomplete block"));
        }
        let mut unused = self.fft_len - self.data.len() - self.pilots.len();
        if unused == 0 {
            return Err(PhyError::InvalidParameter("no unused bins"));
        }
        unused *= bins.len() / self.fft_len;
        let used = |bin| self.data.contains(&bin) || self.pilots.contains(&bin);
        let power: f64 = (0..self.fft_len)
            .filter(|&bin| !used(bin))
            .flat_map(|bin| bins.iter().skip(bin).step_by(self.fft_len))
            .map(|v| f64::from(v.re).powi(2) + f64::from(v.im).powi(2))
            .sum();
        let variance = (power / unused as f64) as f32;
        if !variance.is_finite() {
            return Err(PhyError::InvalidParameter("noise variance"));
        }
        Ok(variance)
    }
}
