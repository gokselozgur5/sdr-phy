//! Seeded uncoded BER sweeps for offline command-line reports.

use sdr_dsp::PhyError;

/// Errors from validating or running a BER sweep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BerError {
    /// A constructor or CLI argument is outside the supported range.
    InvalidParameter(&'static str),
    /// The sweep produced no operating points.
    EmptySweep,
    /// Start, stop, step or stop limits cannot form a measurement.
    ImpossibleRange,
    /// Received decisions were shorter than the transmitted bits.
    MissingSamples { expected: usize, provided: usize },
    /// The caller output cannot hold the next complete record.
    BufferTooSmall { required: usize, provided: usize },
    /// A modem or channel block rejected the request.
    Phy(PhyError),
}

impl From<PhyError> for BerError {
    fn from(error: PhyError) -> Self {
        Self::Phy(error)
    }
}

/// Uncoded constellations supported by the BER runner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modulation {
    /// One bit per symbol.
    Bpsk,
    /// Two bits per symbol.
    Qpsk,
    /// Four bits per Gray-coded symbol.
    Qam16,
}

impl Modulation {
    /// Canonical lowercase name written in BER reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bpsk => "bpsk",
            Self::Qpsk => "qpsk",
            Self::Qam16 => "qam16",
        }
    }

    /// Parses a canonical modulation name.
    pub fn parse(name: &str) -> Result<Self, BerError> {
        match name {
            "bpsk" => Ok(Self::Bpsk),
            "qpsk" => Ok(Self::Qpsk),
            "qam16" => Ok(Self::Qam16),
            _ => Err(BerError::InvalidParameter("modulation")),
        }
    }

    /// Returns the number of bits represented by each symbol.
    pub fn bits_per_symbol(self) -> usize {
        match self {
            Self::Bpsk => 1,
            Self::Qpsk => 2,
            Self::Qam16 => 4,
        }
    }
}
