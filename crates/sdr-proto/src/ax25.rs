use sdr_dsp::PhyError;

/// Maximum AX.25 address fields: destination, source, and eight digipeaters.
pub const AX25_MAX_ADDRESSES: usize = 10;
/// Maximum AX.25 information field length in octets.
pub const AX25_MAX_INFO: usize = 256;
const ADDRESS_LEN: usize = 7;

/// Decoded AX.25 address and payload fields from one stored packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ax25Observation {
    pub destination: [u8; 6],
    pub dest_ssid: u8,
    pub source: [u8; 6],
    pub source_ssid: u8,
    pub address_count: u8,
    pub control: u8,
    pub payload_len: u16,
    pub payload: [u8; AX25_MAX_INFO + 1],
}

fn decode_address(raw: &[u8]) -> Result<([u8; 6], u8, bool), PhyError> {
    if raw.len() < ADDRESS_LEN {
        return Err(PhyError::InvalidParameter("address"));
    }
    let mut callsign = [b' '; 6];
    for i in 0..6 {
        if raw[i] & 1 != 0 {
            return Err(PhyError::InvalidParameter("address"));
        }
        callsign[i] = raw[i] >> 1;
    }
    let ssid = (raw[6] >> 1) & 0x0f;
    Ok((callsign, ssid, raw[6] & 1 == 1))
}
