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
}
