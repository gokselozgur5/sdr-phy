//! Stereo PCM WAV capture reader for complex IQ samples.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

const PCM_FORMAT: u16 = 1;
const STEREO_CHANNELS: u16 = 2;
const PCM_BITS: u16 = 16;
const FRAME_BYTES: u16 = 4;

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

fn read_at(file: &mut File, buf: &mut [u8], offset: u64) -> Result<(), WavError> {
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(buf).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            WavError::TruncatedChunk { offset }
        } else {
            WavError::Io(error)
        }
    })
}

fn parse_fmt(file: &mut File, payload: u64, size: u32) -> Result<(), WavError> {
    if size < 16 {
        return Err(WavError::TruncatedChunk { offset: payload });
    }
    let mut fmt = [0u8; 16];
    read_at(file, &mut fmt, payload)?;
    let format = u16::from_le_bytes([fmt[0], fmt[1]]);
    let channels = u16::from_le_bytes([fmt[2], fmt[3]]);
    let block_align = u16::from_le_bytes([fmt[12], fmt[13]]);
    let bits = u16::from_le_bytes([fmt[14], fmt[15]]);
    if format != PCM_FORMAT {
        return Err(WavError::UnsupportedFormat("pcm"));
    }
    if channels != STEREO_CHANNELS {
        return Err(WavError::UnsupportedFormat("channels"));
    }
    if bits != PCM_BITS || block_align != FRAME_BYTES {
        return Err(WavError::UnsupportedFormat("layout"));
    }
    Ok(())
}
