//! Offline frequency estimation from a repeated complex preamble.

use std::fmt;

/// Reasons a repeated-preamble estimate could not be computed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoarseFrequencyError {
    /// The two preamble periods must have the same nonzero length.
    InvalidLength,
    /// A power or correlation threshold is out of range.
    InvalidThreshold,
    /// A sample component is NaN or infinite.
    NonFiniteSample,
    /// At least one period has insufficient mean power.
    InsufficientPower,
    /// The normalized magnitude of the complex correlation is too low.
    InsufficientCorrelation,
}

impl fmt::Display for CoarseFrequencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidLength => "preamble periods must have the same nonzero length",
            Self::InvalidThreshold => "invalid power or correlation threshold",
            Self::NonFiniteSample => "preamble contains a non-finite sample",
            Self::InsufficientPower => "preamble period has insufficient mean power",
            Self::InsufficientCorrelation => "preamble correlation is too low",
        })
    }
}

impl std::error::Error for CoarseFrequencyError {}

#[derive(Clone, Copy, Default)]
struct CompensatedSum {
    sum: f64,
    correction: f64,
}

impl CompensatedSum {
    fn add(&mut self, value: f64) {
        let next = self.sum + value;
        // Neumaier compensation also handles terms larger than the running sum.
        self.correction += if self.sum.abs() >= value.abs() {
            (self.sum - next) + value
        } else {
            (value - next) + self.sum
        };
        self.sum = next;
    }

    fn total(self) -> f64 {
        self.sum + self.correction
    }
}

/// Converts a coarse estimate in cycles per sample to the radians per symbol
/// that [`CostasLoop::seed_frequency`](crate::carrier::CostasLoop::seed_frequency)
/// takes. Returns `None` for zero samples per symbol or a non-finite result.
/// The value is not clamped to the loop's frequency limit.
pub fn radians_per_symbol(cycles_per_sample: f64, samples_per_symbol: usize) -> Option<f64> {
    let radians = cycles_per_sample * std::f64::consts::TAU * samples_per_symbol as f64;
    (samples_per_symbol != 0 && radians.is_finite()).then_some(radians)
}

/// Estimates the signed frequency offset in cycles per sample from two
/// consecutive, aligned copies of a preamble. Positive means increasing phase.
/// For a period of N samples, the result is in [-1/(2N), 1/(2N)).
/// Offsets separated by integer multiples of 1/N are indistinguishable.
///
/// Both periods need mean squared magnitude at least `min_mean_power`
/// (finite and positive). The normalized correlation magnitude must be at
/// least `min_correlation` (in (0, 1]), with a relative roundoff allowance
/// of four times `f64::EPSILON`. Zero correlation is always rejected.
pub fn estimate_coarse_frequency(
    first: &[sdr_dsp::Iq32],
    second: &[sdr_dsp::Iq32],
    min_mean_power: f64,
    min_correlation: f64,
) -> Result<f64, CoarseFrequencyError> {
    use std::f64::consts::TAU;

    if first.is_empty() || first.len() != second.len() {
        return Err(CoarseFrequencyError::InvalidLength);
    }
    if !(min_mean_power.is_finite()
        && min_mean_power > 0.0
        && 0.0 < min_correlation
        && min_correlation <= 1.0)
    {
        return Err(CoarseFrequencyError::InvalidThreshold);
    }
    let [mut real, mut imag, mut first_energy, mut second_energy] = [CompensatedSum::default(); 4];
    for (a, b) in first.iter().zip(second) {
        let (ar, ai, br, bi) = (a.re as f64, a.im as f64, b.re as f64, b.im as f64);
        if ![ar, ai, br, bi].into_iter().all(f64::is_finite) {
            return Err(CoarseFrequencyError::NonFiniteSample);
        }
        real.add(ar * br + ai * bi);
        imag.add(ar * bi - ai * br);
        first_energy.add(ar * ar + ai * ai);
        second_energy.add(br * br + bi * bi);
    }
    let (real, imag) = (real.total(), imag.total());
    let (first_energy, second_energy) = (first_energy.total(), second_energy.total());
    let period = first.len() as f64;
    if first_energy.min(second_energy) / period < min_mean_power {
        return Err(CoarseFrequencyError::InsufficientPower);
    }
    let correlation = real.hypot(imag) / (first_energy * second_energy).sqrt();
    // Allow rounding in the magnitude, energy normalization, and division.
    let roundoff = min_correlation * (4.0 * f64::EPSILON);
    if correlation == 0.0 || min_correlation - correlation > roundoff {
        return Err(CoarseFrequencyError::InsufficientCorrelation);
    }
    let bound = 0.5 / period;
    if real < 0.0 && imag == 0.0 {
        return Ok(-bound);
    }

    // A phase just below PI can round to PI. Keep it inside the interval.
    let offset = (imag.atan2(real) / TAU) / period;
    Ok(offset.clamp(-bound, bound.next_down()))
}
