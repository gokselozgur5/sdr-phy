//! Local IQ byte-stream reader with cancellation and drain.

use std::io;

/// Interleaved sample layout of a local IQ byte stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipeFormat {
    /// Unsigned eight-bit in-phase then quadrature bytes.
    Cu8,
    /// Signed sixteen-bit little-endian in-phase then quadrature.
    Cs16Le,
}

impl PipeFormat {
    fn record_len(self) -> usize {
        match self {
            Self::Cu8 => 2,
            Self::Cs16Le => 4,
        }
    }
}

/// Errors from reading or stopping a local IQ pipe.
#[derive(Debug)]
pub enum PipeError {
    /// The underlying byte source failed.
    Io(io::Error),
    /// A constructor argument is outside the supported range.
    InvalidParameter(&'static str),
    /// The source ended inside a sample at `offset` with `pending` bytes.
    TruncatedRecord { offset: u64, pending: usize },
}

impl From<io::Error> for PipeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Outcome of releasing a local IQ reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// The caller cancelled after `accepted` full records.
    Cancelled { accepted: usize },
    /// The source ended on a record boundary after `accepted` records.
    EndOfStream { accepted: usize },
}
