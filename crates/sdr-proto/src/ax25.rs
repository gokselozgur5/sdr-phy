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
