use crate::output_len;
use sdr_dsp::PhyError;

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
}
