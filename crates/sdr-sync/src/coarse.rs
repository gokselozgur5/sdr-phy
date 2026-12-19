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
