use sdr_dsp::PhyError;

const CRC24_POLY: u32 = 0x00ff_f409;

/// Decoded Mode S / ADS-B fields from one stored frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdsbObservation {
    pub downlink_format: u8,
    pub capability: u8,
    pub icao: u32,
    pub type_code: u8,
    pub parity: u32,
    pub len: u8,
    pub bytes: [u8; 14],
}

/// Returns the 24-bit Mode S CRC remainder of `bytes`.
pub fn crc24(bytes: &[u8]) -> u32 {
    let mut crc = 0u32;
    for &byte in bytes {
        crc ^= u32::from(byte) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if crc & 0x0100_0000 != 0 {
                crc ^= CRC24_POLY | 0x0100_0000;
            }
        }
    }
    crc & 0x00ff_ffff
}

fn parity_of(frame: &[u8]) -> u32 {
    let n = frame.len();
    u32::from_be_bytes([0, frame[n - 3], frame[n - 2], frame[n - 1]])
}

/// Parses a complete 7-byte or 14-byte Mode S frame after CRC checks.
pub fn decode_frame(frame: &[u8]) -> Result<AdsbObservation, PhyError> {
    if frame.len() != 7 && frame.len() != 14 {
        return Err(PhyError::InvalidParameter("frame length"));
    }
    let downlink_format = frame[0] >> 3;
    let expected_len = if downlink_format >= 16 { 14 } else { 7 };
    if frame.len() != expected_len {
        return Err(PhyError::InvalidParameter("downlink format length"));
    }
    let computed = crc24(frame);
    let expected = parity_of(frame);
    if computed != 0 {
        return Err(PhyError::CrcMismatch { expected, computed });
    }
    let mut bytes = [0u8; 14];
    bytes[..frame.len()].copy_from_slice(frame);
    Ok(AdsbObservation {
        downlink_format,
        capability: frame[0] & 0x07,
        icao: u32::from_be_bytes([0, frame[1], frame[2], frame[3]]),
        type_code: if frame.len() == 14 { frame[4] >> 3 } else { 0 },
        parity: expected,
        len: frame.len() as u8,
        bytes,
    })
}
