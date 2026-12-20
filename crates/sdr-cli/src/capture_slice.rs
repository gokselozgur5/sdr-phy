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

/// Converts a sample start into a cu8 byte offset, rejecting overflow.
pub fn pair_byte_offset(start: u64, count: u64) -> Result<u64, CaptureSliceError> {
    start
        .checked_mul(CU8_PAIR_BYTES)
        .ok_or(CaptureSliceError::ByteOffsetOverflow { start, count })
}

/// Returns the exclusive sample end, rejecting overflow of `start + count`.
pub fn interval_end(start: u64, count: u64) -> Result<u64, CaptureSliceError> {
    start
        .checked_add(count)
        .ok_or(CaptureSliceError::ByteOffsetOverflow { start, count })
}
