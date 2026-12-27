use sdr_dsp::{Iq32, PhyError, PowerSum};

fn window(samples: &[Iq32], start: usize, len: usize) -> Result<&[Iq32], PhyError> {
    let end = start
        .checked_add(len)
        .ok_or(PhyError::InvalidParameter("interval"))?;
    samples
        .get(start..end)
        .ok_or(PhyError::InvalidParameter("interval"))
}

fn mean_power(samples: &[Iq32]) -> Result<f64, PhyError> {
    let mut sum = PowerSum::new();
    sum.accumulate(samples)?;
    Ok(sum.total() / samples.len() as f64)
}

/// Linear SNR outcome for one aligned observation interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SnrRatio {
    /// Finite ratio of mean signal power to mean residual power.
    Finite(f64),
    /// Residual power is zero and the reference signal is present.
    Infinite,
    /// Mean reference power is zero on the observation interval.
    AbsentReference,
}

/// Mean signal power, residual power, and SNR over one interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleSnr {
    pub signal_power: f64,
    pub residual_power: f64,
    pub ratio: SnrRatio,
}

/// Separates mean signal and residual power on `[start, start + len)`.
///
/// Every difference between `observed` and `reference` counts as noise,
/// including a gain or phase offset.
///
/// With complex Gaussian noise the expected linear ratio over `N > 1` samples
/// is `N / (N - 1)` times the true ratio (0.58 dB at `N = 8`).
pub fn measure_sample_snr(
    reference: &[Iq32],
    observed: &[Iq32],
    start: usize,
    len: usize,
) -> Result<SampleSnr, PhyError> {
    if reference.len() != observed.len() {
        return Err(PhyError::InvalidParameter("alignment"));
    }
    if len == 0 {
        return Err(PhyError::InvalidParameter("interval"));
    }
    let clean = window(reference, start, len)?;
    let noisy = window(observed, start, len)?;
    let signal_power = mean_power(clean)?;
    let mut residual = PowerSum::new();
    for (&sent, &got) in clean.iter().zip(noisy) {
        residual.accumulate(&[Iq32 {
            re: got.re - sent.re,
            im: got.im - sent.im,
        }])?;
    }
    let residual_power = residual.total() / len as f64;
    let ratio = if signal_power == 0.0 {
        SnrRatio::AbsentReference
    } else if residual_power == 0.0 {
        SnrRatio::Infinite
    } else {
        SnrRatio::Finite(signal_power / residual_power)
    };
    Ok(SampleSnr {
        signal_power,
        residual_power,
        ratio,
    })
}
