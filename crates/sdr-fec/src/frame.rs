use sdr_dsp::PhyError;

pub(crate) const HEADER_LEN: usize = 4;
pub(crate) const TRAILER_LEN: usize = 4;

/// Encodes one frame into a caller-provided buffer.
///
/// The header contains the payload byte length and its bitwise complement as
/// little-endian u16 words. The payload follows unchanged, then its
/// CRC-32/ISO-HDLC as a little-endian u32. Payload lengths from 0 through
/// 65535 are supported.
///
/// Returns the number of bytes written. Any unused output suffix and, on
/// error, the entire output buffer remain untouched.
pub fn encode_frame(payload: &[u8], output: &mut [u8]) -> Result<usize, PhyError> {
    let length =
        u16::try_from(payload.len()).map_err(|_| PhyError::InvalidParameter("payload length"))?;
    let payload_end = HEADER_LEN + usize::from(length);
    let required = payload_end + TRAILER_LEN;
    require_capacity(required, output.len())?;

    output[..2].copy_from_slice(&length.to_le_bytes());
    output[2..HEADER_LEN].copy_from_slice(&(!length).to_le_bytes());
    output[HEADER_LEN..payload_end].copy_from_slice(payload);
    output[payload_end..required].copy_from_slice(&crc32(payload).to_le_bytes());
    Ok(required)
}

/// Accumulates CRC-32/ISO-HDLC over borrowed frame payload fragments.
pub struct PayloadCrc {
    remaining: usize,
    crc: u32,
}

impl PayloadCrc {
    /// Starts a checksum for a payload of up to 65535 bytes.
    pub fn new(payload_len: usize) -> Result<Self, PhyError> {
        u16::try_from(payload_len).map_err(|_| PhyError::InvalidParameter("payload length"))?;
        Ok(Self {
            remaining: payload_len,
            crc: u32::MAX,
        })
    }

    /// Consumes the fragment without retaining it. An oversized fragment is
    /// rejected in full with `InvalidParameter("payload length")`.
    pub fn update(&mut self, fragment: &[u8]) -> Result<(), PhyError> {
        let remaining = self
            .remaining
            .checked_sub(fragment.len())
            .ok_or(PhyError::InvalidParameter("payload length"))?;
        self.crc = update_crc32(self.crc, fragment);
        self.remaining = remaining;
        Ok(())
    }

    /// Returns the checksum once the declared length has been supplied.
    /// Inspection does not change the accumulator.
    pub fn checksum(&self) -> Result<u32, PhyError> {
        if self.remaining != 0 {
            return Err(PhyError::InvalidParameter("payload length"));
        }
        Ok(!self.crc)
    }
}

fn crc32(payload: &[u8]) -> u32 {
    !update_crc32(u32::MAX, payload)
}

fn update_crc32(mut crc: u32, payload: &[u8]) -> u32 {
    const REFLECTED_POLYNOMIAL: u32 = 0xedb8_8320;

    for &byte in payload {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (REFLECTED_POLYNOMIAL & mask);
        }
    }
    crc
}

pub(crate) fn frame_len(header: &[u8], capacity: usize) -> Result<usize, PhyError> {
    let length = u16::from_le_bytes([header[0], header[1]]);
    let complement = u16::from_le_bytes([header[2], header[3]]);
    if complement != !length {
        return Err(PhyError::InvalidParameter("frame length complement"));
    }
    let required = HEADER_LEN + usize::from(length) + TRAILER_LEN;
    if required > capacity {
        return Err(PhyError::InvalidParameter("frame length exceeds workspace"));
    }
    Ok(required)
}

pub(crate) fn validate_crc(frame: &[u8]) -> Result<(), PhyError> {
    let (data, trailer) = frame.split_at(frame.len() - TRAILER_LEN);
    let expected = u32::from_le_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    let computed = crc32(&data[HEADER_LEN..]);
    if computed != expected {
        return Err(PhyError::CrcMismatch { expected, computed });
    }
    Ok(())
}

pub(crate) struct ByteCursor<'a> {
    bytes: &'a [u8],
    origin: usize,
    examined: usize,
}

impl<'a> ByteCursor<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            origin: bytes.len(),
            examined: 0,
        }
    }
    pub(crate) fn len(&self) -> usize {
        self.bytes.len()
    }
    pub(crate) fn consumed(&self) -> usize {
        self.origin - self.bytes.len()
    }
    pub(crate) fn examined(&self) -> usize {
        self.examined
    }
    fn prefix(&mut self, count: usize) -> &'a [u8] {
        self.examined += count;
        &self.bytes[..count]
    }
    fn advance(&mut self, count: usize) {
        self.bytes = &self.bytes[count..];
    }
}

pub(crate) fn fill_to(buffer: &mut [u8], filled: &mut usize, input: &mut ByteCursor<'_>) -> bool {
    let count = (buffer.len() - *filled).min(input.len());
    let prefix = input.prefix(count);
    buffer[*filled..*filled + count].copy_from_slice(prefix);
    input.advance(count);
    *filled += count;
    *filled == buffer.len()
}

pub(crate) fn require_capacity(required: usize, provided: usize) -> Result<(), PhyError> {
    if provided < required {
        return Err(PhyError::BufferTooSmall { required, provided });
    }
    Ok(())
}
