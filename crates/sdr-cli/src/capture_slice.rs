//! Exact sample-interval reads from a long interleaved IQ recording.

use std::io;

/// Bytes in one interleaved unsigned eight-bit IQ pair.
pub const CU8_PAIR_BYTES: u64 = 2;

/// Errors from reading a sample interval out of a capture file.
#[derive(Debug)]
pub enum CaptureSliceError {
    /// The underlying file operation failed.
    Io(io::Error),
    /// A constructor argument is outside the supported range.
    InvalidParameter(&'static str),
    /// The sample start cannot be converted to a byte offset.
    ByteOffsetOverflow { start: u64, count: u64 },
    /// The requested interval extends past the samples present at EOF.
    IntervalBeyondEof {
        start: u64,
        count: u64,
        samples: u64,
    },
    /// The source ended with a lone in-phase byte at `offset`.
    IncompletePair { offset: u64 },
}

impl From<io::Error> for CaptureSliceError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
