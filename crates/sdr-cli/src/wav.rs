//! Stereo PCM WAV capture reader for complex IQ samples.

use std::io;

/// Errors from opening or decoding a stereo WAV capture.
#[derive(Debug)]
pub enum WavError {
    /// The underlying file operation failed.
    Io(io::Error),
    /// The caller output cannot hold the requested sample count.
    BufferTooSmall { required: usize, provided: usize },
    /// A constructor argument is outside the supported range.
    InvalidParameter(&'static str),
    /// The container or PCM layout is outside the supported set.
    UnsupportedFormat(&'static str),
    /// A chunk header or payload ends before its declared size.
    TruncatedChunk { offset: u64 },
    /// The data span is not a whole number of stereo frames.
    MisalignedFrame { data_bytes: u32 },
}

impl From<io::Error> for WavError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
