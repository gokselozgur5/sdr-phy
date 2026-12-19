use sdr_dsp::PhyError;

const HEADER_LEN: usize = 4;
const TRAILER_LEN: usize = 4;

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
    if output.len() < required {
        return Err(PhyError::BufferTooSmall {
            required,
            provided: output.len(),
        });
    }

    output[..2].copy_from_slice(&length.to_le_bytes());
    output[2..HEADER_LEN].copy_from_slice(&(!length).to_le_bytes());
    output[HEADER_LEN..payload_end].copy_from_slice(payload);
    output[payload_end..required].copy_from_slice(&crc32(payload).to_le_bytes());
    Ok(required)
}

fn crc32(payload: &[u8]) -> u32 {
    const REFLECTED_POLYNOMIAL: u32 = 0xedb8_8320;

    let mut crc = u32::MAX;
    for &byte in payload {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (REFLECTED_POLYNOMIAL & mask);
        }
    }
    !crc
}
