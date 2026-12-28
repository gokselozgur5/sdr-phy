//! Exact sample-interval reads from a long interleaved IQ recording.

use crate::iqfile::{decode_cu8_pairs, IqFileError};
use sdr_dsp::Iq32;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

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
    /// The block that was read could not be decoded.
    Decode(IqFileError),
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

/// Returns the complete sample count of a cu8 capture, or the EOF length.
pub fn capture_sample_count(path: impl AsRef<Path>) -> Result<u64, CaptureSliceError> {
    let bytes = fs::metadata(path)?.len();
    Ok(bytes / CU8_PAIR_BYTES)
}

/// Rejects an interval that extends past the samples present at EOF.
pub fn require_interval_in_file(
    start: u64,
    count: u64,
    samples: u64,
) -> Result<(), CaptureSliceError> {
    let end = interval_end(start, count)?;
    if end > samples {
        return Err(CaptureSliceError::IntervalBeyondEof {
            start,
            count,
            samples,
        });
    }
    Ok(())
}

/// Reads `[start, start + count)` from a cu8 capture after seeking to `start`.
///
/// A path that is not a regular file is rejected before it is opened, so a FIFO cannot block.
pub fn read_interval(
    path: impl AsRef<Path>,
    start: u64,
    count: u64,
    block_samples: usize,
) -> Result<Vec<Iq32>, CaptureSliceError> {
    if block_samples == 0 {
        return Err(CaptureSliceError::InvalidParameter("block_samples"));
    }
    let byte_offset = pair_byte_offset(start, count)?;
    interval_end(start, count)?
        .checked_mul(CU8_PAIR_BYTES)
        .ok_or(CaptureSliceError::ByteOffsetOverflow { start, count })?;
    if !fs::metadata(path.as_ref())?.is_file() {
        return Err(CaptureSliceError::InvalidParameter("path"));
    }
    let mut file = File::open(path)?;
    let bytes = file.metadata()?.len();
    let samples = bytes / CU8_PAIR_BYTES;
    if let Err(error) = require_interval_in_file(start, count, samples) {
        // Only the lone trailing byte stops a request ending one sample past EOF.
        if !bytes.is_multiple_of(CU8_PAIR_BYTES)
            && start <= samples
            && interval_end(start, count)? == samples + 1
        {
            return Err(CaptureSliceError::IncompletePair { offset: bytes - 1 });
        }
        return Err(error);
    }
    let want = usize::try_from(count).map_err(|_| CaptureSliceError::InvalidParameter("count"))?;
    let mut output = vec![Iq32::default(); want];
    if want == 0 {
        return Ok(output);
    }
    file.seek(SeekFrom::Start(byte_offset))?;
    let mut block = vec![0u8; want.min(block_samples) * CU8_PAIR_BYTES as usize];
    let mut written = 0;
    while written < want {
        let take = (want - written).min(block_samples);
        let bytes = &mut block[..take * CU8_PAIR_BYTES as usize];
        file.read_exact(bytes)?;
        decode_cu8_pairs(bytes, &mut output[written..written + take])
            .map_err(CaptureSliceError::Decode)?;
        written += take;
    }
    Ok(output)
}
