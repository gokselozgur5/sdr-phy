//! Normalize recorded integer IQ components with explicit endianness.

use crate::iqfile::decode_cu8;

/// Full-scale divisor for signed sixteen-bit components.
const CS16_SCALE: f32 = 32768.0;

/// Integer IQ encodings supported by recorded captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IqSampleFormat {
    /// Unsigned eight-bit offset-binary in-phase then quadrature.
    Cu8,
    /// Signed sixteen-bit in-phase then quadrature.
    Cs16,
}

impl IqSampleFormat {
    fn pair_len(self) -> usize {
        match self {
            Self::Cu8 => 2,
            Self::Cs16 => 4,
        }
    }
}

/// Byte order of multi-byte integer components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteOrder {
    /// Least significant byte first.
    Little,
    /// Most significant byte first.
    Big,
    /// Host order. Rejected because it is not portable.
    Native,
}

/// Errors from normalizing recorded integer IQ components.
#[derive(Debug)]
pub enum FormatError {
    /// The caller output cannot hold the decoded sample count.
    BufferTooSmall { required: usize, provided: usize },
    /// A constructor argument is outside the supported range.
    InvalidParameter(&'static str),
    /// Decoding requires an explicit little or big endian order.
    AmbiguousByteOrder,
    /// The stream ended with a partial complex pair at `offset`.
    IncompletePair { offset: u64 },
}

/// Converts one signed sixteen-bit component to a normalized float.
///
/// `-32768` maps to `-1.0`. The midpoint `0` maps to `0.0`. Full-scale
/// `32767` maps to `32767/32768`.
pub fn decode_cs16(component: i16) -> f32 {
    f32::from(component) / CS16_SCALE
}

fn require_explicit_order(order: ByteOrder) -> Result<(), FormatError> {
    match order {
        ByteOrder::Native => Err(FormatError::AmbiguousByteOrder),
        ByteOrder::Little | ByteOrder::Big => Ok(()),
    }
}

fn parse_cs16(bytes: [u8; 2], order: ByteOrder) -> Result<i16, FormatError> {
    require_explicit_order(order)?;
    Ok(match order {
        ByteOrder::Little => i16::from_le_bytes(bytes),
        ByteOrder::Big => i16::from_be_bytes(bytes),
        ByteOrder::Native => return Err(FormatError::AmbiguousByteOrder),
    })
}

fn decode_pair(
    format: IqSampleFormat,
    order: ByteOrder,
    bytes: &[u8],
) -> Result<sdr_dsp::Iq32, FormatError> {
    require_explicit_order(order)?;
    Ok(match format {
        IqSampleFormat::Cu8 => sdr_dsp::Iq32 {
            re: decode_cu8(bytes[0]),
            im: decode_cu8(bytes[1]),
        },
        IqSampleFormat::Cs16 => sdr_dsp::Iq32 {
            re: decode_cs16(parse_cs16([bytes[0], bytes[1]], order)?),
            im: decode_cs16(parse_cs16([bytes[2], bytes[3]], order)?),
        },
    })
}

/// Decodes complete interleaved pairs from `bytes` into `output`.
///
/// A leftover partial pair is rejected and is not given a fabricated
/// quadrature component. A short output leaves `output` unchanged.
pub fn convert_pairs(
    format: IqSampleFormat,
    order: ByteOrder,
    bytes: &[u8],
    output: &mut [sdr_dsp::Iq32],
) -> Result<usize, FormatError> {
    require_explicit_order(order)?;
    let pair_len = format.pair_len();
    if !bytes.len().is_multiple_of(pair_len) {
        return Err(FormatError::IncompletePair {
            offset: (bytes.len() - bytes.len() % pair_len) as u64,
        });
    }
    let samples = bytes.len() / pair_len;
    if output.len() < samples {
        return Err(FormatError::BufferTooSmall {
            required: samples,
            provided: output.len(),
        });
    }
    for (index, sample) in output.iter_mut().enumerate().take(samples) {
        let start = index * pair_len;
        *sample = decode_pair(format, order, &bytes[start..start + pair_len])?;
    }
    Ok(samples)
}

/// Streaming normalizer that keeps a pending half pair across calls.
#[derive(Debug)]
pub struct FormatConverter {
    format: IqSampleFormat,
    order: ByteOrder,
    pending: [u8; 4],
    pending_len: usize,
    offset: u64,
}

impl FormatConverter {
    /// Builds a converter for `format` with an explicit `order`.
    pub fn new(format: IqSampleFormat, order: ByteOrder) -> Result<Self, FormatError> {
        require_explicit_order(order)?;
        Ok(Self {
            format,
            order,
            pending: [0; 4],
            pending_len: 0,
            offset: 0,
        })
    }

    /// Returns the byte offset of the next unread source byte.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Returns how many bytes of a partial pair are currently held.
    pub fn pending_len(&self) -> usize {
        self.pending_len
    }

    /// Appends `bytes` and writes every complete pair into `output`.
    ///
    /// A short output leaves pending bytes and `output` unchanged. A leftover
    /// half pair stays pending for the next call.
    pub fn push(
        &mut self,
        bytes: &[u8],
        output: &mut [sdr_dsp::Iq32],
    ) -> Result<usize, FormatError> {
        let pair_len = self.format.pair_len();
        let samples = (self.pending_len + bytes.len()) / pair_len;
        if output.len() < samples {
            return Err(FormatError::BufferTooSmall {
                required: samples,
                provided: output.len(),
            });
        }
        let mut written = 0;
        for &byte in bytes {
            self.pending[self.pending_len] = byte;
            self.pending_len += 1;
            self.offset += 1;
            if self.pending_len == pair_len {
                output[written] = decode_pair(self.format, self.order, &self.pending[..pair_len])?;
                written += 1;
                self.pending_len = 0;
            }
        }
        Ok(written)
    }

    /// Rejects a leftover partial pair at end of stream.
    pub fn finish(&self) -> Result<(), FormatError> {
        if self.pending_len == 0 {
            Ok(())
        } else {
            Err(FormatError::IncompletePair {
                offset: self.offset - self.pending_len as u64,
            })
        }
    }
}
