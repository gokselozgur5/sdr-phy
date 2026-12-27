//! Bounded reads of interleaved unsigned 8-bit IQ files.

use sdr_dsp::Iq32;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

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

/// Decodes complete interleaved pairs from `bytes` into `output`.
///
/// An odd leftover byte is rejected at its slice offset and is not given a
/// fabricated quadrature component. A short output leaves `output` unchanged.
pub fn decode_cu8_pairs(bytes: &[u8], output: &mut [Iq32]) -> Result<usize, IqFileError> {
    if !bytes.len().is_multiple_of(2) {
        return Err(IqFileError::IncompletePair {
            offset: (bytes.len() - 1) as u64,
        });
    }
    let samples = bytes.len() / 2;
    if output.len() < samples {
        return Err(IqFileError::BufferTooSmall {
            required: samples,
            provided: output.len(),
        });
    }
    for (pair, sample) in bytes.as_chunks::<2>().0.iter().zip(output.iter_mut()) {
        *sample = Iq32 {
            re: decode_cu8(pair[0]),
            im: decode_cu8(pair[1]),
        };
    }
    Ok(samples)
}

/// Reads an interleaved cu8 IQ file in bounded byte chunks.
#[derive(Debug)]
pub struct IqFileReader {
    file: File,
    buffer: Vec<u8>,
    filled: usize,
    consumed: usize,
    offset: u64,
    eof: bool,
    pending: Option<u8>,
    deferred: Option<IqFileError>,
}

impl IqFileReader {
    /// Opens `path` and reads at most `chunk_bytes` per file operation.
    pub fn open(path: impl AsRef<Path>, chunk_bytes: usize) -> Result<Self, IqFileError> {
        if chunk_bytes == 0 {
            return Err(IqFileError::InvalidParameter("chunk_bytes"));
        }
        Ok(Self {
            file: File::open(path)?,
            buffer: vec![0; chunk_bytes],
            filled: 0,
            consumed: 0,
            offset: 0,
            eof: false,
            pending: None,
            deferred: None,
        })
    }

    /// Returns the byte offset of the next unread source byte.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Reads up to `count` samples into `output`.
    ///
    /// An `Err` means that this call wrote no sample. A failure after at least
    /// one sample returns `Ok` with the count, and the next `read` returns the
    /// error. An I/O error is returned once, and an incomplete pair is returned
    /// by every later `read`. Only `Ok(0)` for a non-zero `count` is the end of
    /// the file, and a count below `count` is not.
    ///
    /// A short output leaves the file position and decoder state unchanged.
    /// A leftover in-phase byte at end of file is rejected with its source
    /// offset and is not given a fabricated quadrature component.
    pub fn read(&mut self, count: usize, output: &mut [Iq32]) -> Result<usize, IqFileError> {
        if count == 0 {
            return Ok(0);
        }
        if output.len() < count {
            return Err(IqFileError::BufferTooSmall {
                required: count,
                provided: output.len(),
            });
        }
        if let Some(error) = self.deferred.take() {
            return Err(error);
        }
        let mut written = 0;
        while written < count {
            match self.next_sample() {
                Ok(Some(sample)) => {
                    output[written] = sample;
                    written += 1;
                }
                Ok(None) => break,
                Err(error) if written == 0 => return Err(error),
                Err(error) => {
                    self.deferred = Some(error);
                    break;
                }
            }
        }
        Ok(written)
    }

    fn next_sample(&mut self) -> Result<Option<Iq32>, IqFileError> {
        let re = match self.pending {
            Some(re) => re,
            None => {
                let Some(re) = self.next_byte()? else {
                    return Ok(None);
                };
                self.pending = Some(re);
                re
            }
        };
        match self.next_byte()? {
            Some(im) => {
                self.pending = None;
                Ok(Some(Iq32 {
                    re: decode_cu8(re),
                    im: decode_cu8(im),
                }))
            }
            None => Err(IqFileError::IncompletePair {
                offset: self.offset - 1,
            }),
        }
    }

    fn next_byte(&mut self) -> Result<Option<u8>, IqFileError> {
        if self.consumed == self.filled {
            if self.eof {
                return Ok(None);
            }
            let n = self.file.read(&mut self.buffer)?;
            self.filled = n;
            self.consumed = 0;
            if n == 0 {
                self.eof = true;
                return Ok(None);
            }
        }
        let byte = self.buffer[self.consumed];
        self.consumed += 1;
        self.offset += 1;
        Ok(Some(byte))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_calls_keep_an_owed_io_error() {
        let name = format!("sdr-cli-owed-io-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, [0, 255, 0, 255]).expect("write fixture");
        let mut reader = IqFileReader::open(&path, 4).expect("open fixture");
        let sentinel = Iq32 { re: 9.0, im: 9.0 };
        let mut output = [sentinel; 3];

        assert_eq!(reader.read(1, &mut output).expect("first sample"), 1);
        reader.file = File::create(&path).expect("write-only handle");
        assert_eq!(reader.read(2, &mut output[1..]).expect("buffered"), 1);
        assert_eq!(reader.read(0, &mut []).expect("empty read"), 0);
        match reader.read(2, &mut output[2..]) {
            Err(IqFileError::BufferTooSmall {
                required: 2,
                provided: 1,
            }) => {}
            other => panic!("expected short buffer, got {other:?}"),
        }
        reader.file = File::open(&path).expect("readable handle");
        match reader.read(1, &mut output[2..]) {
            Err(IqFileError::Io(_)) => {}
            other => panic!("expected owed I/O error, got {other:?}"),
        }
        assert_eq!(output[2], sentinel);
        let _ = std::fs::remove_file(path);
    }
}
