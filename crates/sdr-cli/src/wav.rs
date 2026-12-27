//! Stereo PCM WAV capture reader for complex IQ samples.

use crate::format_convert::decode_cs16;
use sdr_dsp::Iq32;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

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

fn parse_header(file: &mut File) -> Result<(u64, u32), WavError> {
    let file_len = file.seek(SeekFrom::End(0))?;
    if file_len < 12 {
        return Err(WavError::TruncatedChunk { offset: 0 });
    }
    let mut riff = [0u8; 12];
    read_at(file, &mut riff, 0)?;
    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        return Err(WavError::UnsupportedFormat("container"));
    }
    let size = u32::from_le_bytes([riff[4], riff[5], riff[6], riff[7]]);
    let container_end = 8 + u64::from(size);
    if !(12..=file_len).contains(&container_end) {
        return Err(WavError::TruncatedChunk { offset: 0 });
    }
    walk_chunks(file, container_end)
}

fn walk_chunks(file: &mut File, container_end: u64) -> Result<(u64, u32), WavError> {
    let mut cursor = 12u64;
    let mut fmt_seen = false;
    let mut data = None;
    while cursor + 8 <= container_end {
        let mut chunk = [0u8; 8];
        read_at(file, &mut chunk, cursor)?;
        let size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        let payload = cursor + 8;
        if payload + u64::from(size) > container_end {
            return Err(WavError::TruncatedChunk { offset: cursor });
        }
        if &chunk[0..4] == b"fmt " {
            if fmt_seen {
                return Err(WavError::UnsupportedFormat("fmt"));
            }
            parse_fmt(file, payload, size)?;
            fmt_seen = true;
        } else if &chunk[0..4] == b"data" {
            if data.is_some() {
                return Err(WavError::UnsupportedFormat("data"));
            }
            if !size.is_multiple_of(u32::from(FRAME_BYTES)) {
                return Err(WavError::MisalignedFrame { data_bytes: size });
            }
            data = Some((payload, size));
        }
        cursor = payload + u64::from(size) + u64::from(size % 2);
    }
    if cursor != container_end {
        return Err(WavError::TruncatedChunk { offset: cursor });
    }
    if !fmt_seen {
        return Err(WavError::UnsupportedFormat("fmt"));
    }
    data.ok_or(WavError::UnsupportedFormat("data"))
}

/// Decodes one little-endian stereo PCM frame as a complex sample.
///
/// The left channel is in-phase and the right channel is quadrature.
/// Each signed sixteen-bit code is scaled by `decode_cs16`.
pub fn decode_pcm_frame(frame: [u8; 4]) -> Iq32 {
    Iq32 {
        re: decode_cs16(i16::from_le_bytes([frame[0], frame[1]])),
        im: decode_cs16(i16::from_le_bytes([frame[2], frame[3]])),
    }
}

/// Reads stereo PCM WAV samples in bounded byte chunks.
#[derive(Debug)]
pub struct WavReader {
    file: File,
    buffer: Vec<u8>,
    filled: usize,
    consumed: usize,
    remaining: u32,
    offset: u64,
    pending: [u8; 4],
    pending_len: usize,
    deferred: Option<WavError>,
}

impl WavReader {
    /// Opens `path` and reads at most `chunk_bytes` per file operation.
    ///
    /// The file needs exactly one valid `fmt ` chunk and exactly one `data`
    /// chunk.
    /// The RIFF size must fit the file, so the `0` or `u32::MAX` size that an
    /// unfinished recorder output carries is refused.
    pub fn open(path: impl AsRef<Path>, chunk_bytes: usize) -> Result<Self, WavError> {
        if chunk_bytes == 0 {
            return Err(WavError::InvalidParameter("chunk_bytes"));
        }
        let mut file = File::open(path)?;
        let (data_offset, data_bytes) = parse_header(&mut file)?;
        file.seek(SeekFrom::Start(data_offset))?;
        Ok(Self {
            file,
            buffer: vec![0; chunk_bytes],
            filled: 0,
            consumed: 0,
            remaining: data_bytes,
            offset: data_offset,
            pending: [0; 4],
            pending_len: 0,
            deferred: None,
        })
    }

    /// Returns the byte offset of the next unread source byte.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Reads up to `count` samples into `output`.
    ///
    /// An `Err` means that this call wrote no frame.
    /// A failure after at least one frame returns `Ok` with the count, and the
    /// next call returns the error.
    /// Only `Ok(0)` for a non-zero `count` is the end of the data chunk, and a
    /// count below `count` is not.
    /// A short output leaves the file position and decoder state unchanged.
    /// A half-read frame is kept, and a later call continues it.
    /// An I/O error is returned once, and a truncated chunk is returned by
    /// every later call while the file stays short.
    pub fn read(&mut self, count: usize, output: &mut [Iq32]) -> Result<usize, WavError> {
        if count == 0 {
            return Ok(0);
        }
        if output.len() < count {
            return Err(WavError::BufferTooSmall {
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

    fn next_sample(&mut self) -> Result<Option<Iq32>, WavError> {
        if self.remaining == 0 {
            return Ok(None);
        }
        while self.pending_len < usize::from(FRAME_BYTES) {
            let byte = self.next_byte()?.ok_or(WavError::TruncatedChunk {
                offset: self.offset,
            })?;
            self.pending[self.pending_len] = byte;
            self.pending_len += 1;
        }
        self.pending_len = 0;
        self.remaining -= u32::from(FRAME_BYTES);
        Ok(Some(decode_pcm_frame(self.pending)))
    }

    fn next_byte(&mut self) -> Result<Option<u8>, WavError> {
        if self.consumed == self.filled {
            if self.remaining == 0 {
                return Ok(None);
            }
            let want = self.buffer.len().min(self.remaining as usize);
            let n = self.file.read(&mut self.buffer[..want])?;
            self.filled = n;
            self.consumed = 0;
            if n == 0 {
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

    const WAV: [u8; 56] = *b"RIFF\x30\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x0c\0\0\0\x01\0\xff\xff\x02\0\xfe\xff\x03\0\xfd\xff";

    #[test]
    fn empty_calls_keep_an_owed_io_error() {
        let name = format!("sdr-cli-wav-owed-io-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, WAV).expect("write fixture");
        let mut reader = WavReader::open(&path, 8).expect("open fixture");
        let sentinel = Iq32 { re: 9.0, im: 9.0 };
        let mut output = [sentinel; 3];

        assert_eq!(reader.read(1, &mut output).expect("first frame"), 1);
        let write_only = std::fs::OpenOptions::new().write(true).open(&path);
        reader.file = write_only.expect("write-only handle");
        assert_eq!(reader.read(2, &mut output[1..]).expect("buffered"), 1);
        assert_eq!(reader.read(0, &mut []).expect("empty read"), 0);
        match reader.read(2, &mut output[2..]) {
            Err(WavError::BufferTooSmall {
                required: 2,
                provided: 1,
            }) => {}
            other => panic!("expected short buffer, got {other:?}"),
        }
        reader.file = File::open(&path).expect("readable handle");
        match reader.read(1, &mut output[2..]) {
            Err(WavError::Io(_)) => {}
            other => panic!("expected owed I/O error, got {other:?}"),
        }
        assert_eq!(output[2], sentinel);
        let _ = std::fs::remove_file(path);
    }
}
