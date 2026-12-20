//! Bounded reads of interleaved unsigned 8-bit IQ files.

use std::io;

/// Offset-binary center used by unsigned RTL-SDR captures.
const CU8_CENTER: f32 = 127.5;

/// Errors from opening or decoding an interleaved IQ file.
#[derive(Debug)]
pub enum IqFileError {
    /// The underlying file operation failed.
    Io(io::Error),
    /// The caller output cannot hold the requested sample count.
    BufferTooSmall { required: usize, provided: usize },
    /// A constructor argument is outside the supported range.
    InvalidParameter(&'static str),
    /// The source ended with a lone in-phase byte at `offset`.
    IncompletePair { offset: u64 },
}

impl From<io::Error> for IqFileError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Converts one unsigned offset-binary component to a centered float.
///
/// Zero maps to `-1.0` and full-scale `255` maps to `1.0`. The midpoint
/// lies between codes `127` and `128`.
pub fn decode_cu8(component: u8) -> f32 {
    (f32::from(component) - CU8_CENTER) / CU8_CENTER
}
