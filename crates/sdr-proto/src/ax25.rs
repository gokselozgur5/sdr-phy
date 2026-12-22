use crate::{HdlcDecoder, MAX_FRAME};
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

/// One AX.25 address in wire order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ax25Address {
    pub callsign: [u8; 6],
    /// Original seventh address octet, preserving all flags.
    pub ssid_octet: u8,
}

impl Ax25Address {
    pub fn ssid(&self) -> u8 {
        (self.ssid_octet >> 1) & 0x0f
    }

    pub fn flags(&self) -> u8 {
        self.ssid_octet & 0xe1
    }
}

/// Fixed-capacity AX.25 address path, starting with destination and source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ax25Path {
    entries: [Ax25Address; AX25_MAX_ADDRESSES],
    len: usize,
}

impl Ax25Path {
    pub fn as_slice(&self) -> &[Ax25Address] {
        &self.entries[..self.len]
    }
}

fn decode_address(raw: &[u8]) -> Result<Ax25Address, PhyError> {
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
    Ok(Ax25Address {
        callsign,
        ssid_octet: raw[6],
    })
}

struct ParsedAddresses {
    destination: [u8; 6],
    dest_ssid: u8,
    source: [u8; 6],
    source_ssid: u8,
    path: Ax25Path,
    count: u8,
    offset: usize,
}

fn parse_addresses(data: &[u8]) -> Result<ParsedAddresses, PhyError> {
    let mut offset = 0usize;
    let mut count = 0usize;
    let mut destination = [b' '; 6];
    let mut dest_ssid = 0u8;
    let mut source = [b' '; 6];
    let mut source_ssid = 0u8;
    let mut path = Ax25Path::default();
    loop {
        if count == AX25_MAX_ADDRESSES {
            return Err(PhyError::InvalidParameter("address count"));
        }
        let address = decode_address(&data[offset..])?;
        path.entries[count] = address;
        if count == 0 {
            destination = address.callsign;
            dest_ssid = address.ssid();
        } else if count == 1 {
            source = address.callsign;
            source_ssid = address.ssid();
        }
        count += 1;
        offset += ADDRESS_LEN;
        if address.ssid_octet & 1 != 0 {
            break;
        }
        if offset >= data.len() {
            return Err(PhyError::InvalidParameter("address"));
        }
    }
    if count < 2 {
        return Err(PhyError::InvalidParameter("address count"));
    }
    path.len = count;
    Ok(ParsedAddresses {
        path,
        destination,
        dest_ssid,
        source,
        source_ssid,
        count: count as u8,
        offset,
    })
}

/// Parses destination, source, control, and payload from a destuffed AX.25 packet.
pub fn decode_ax25(packet: &[u8]) -> Result<Ax25Observation, PhyError> {
    decode_ax25_with_path(packet).map(|(observation, _)| observation)
}

/// Parses a destuffed AX.25 packet and its complete address path.
pub fn decode_ax25_with_path(packet: &[u8]) -> Result<(Ax25Observation, Ax25Path), PhyError> {
    let parsed = parse_addresses(packet)?;
    if parsed.offset >= packet.len() {
        return Err(PhyError::InvalidParameter("control"));
    }
    let control = packet[parsed.offset];
    let payload_bytes = &packet[parsed.offset + 1..];
    if payload_bytes.len() > AX25_MAX_INFO + 1 {
        return Err(PhyError::InvalidParameter("payload"));
    }
    let mut payload = [0u8; AX25_MAX_INFO + 1];
    payload[..payload_bytes.len()].copy_from_slice(payload_bytes);
    let observation = Ax25Observation {
        destination: parsed.destination,
        dest_ssid: parsed.dest_ssid,
        source: parsed.source,
        source_ssid: parsed.source_ssid,
        address_count: parsed.count,
        control,
        payload_len: payload_bytes.len() as u16,
        payload,
    };
    Ok((observation, parsed.path))
}

/// Streaming AX.25 decoder for stored HDLC bit vectors.
pub struct Ax25Decoder {
    hdlc: HdlcDecoder,
    pending: Option<(Ax25Observation, Ax25Path)>,
    path: Ax25Path,
    frame: [u8; MAX_FRAME],
}

impl Default for Ax25Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Ax25Decoder {
    /// Starts hunting with no retained observation.
    pub fn new() -> Self {
        Self {
            hdlc: HdlcDecoder::new(),
            pending: None,
            path: Ax25Path::default(),
            frame: [0; MAX_FRAME],
        }
    }

    /// Returns the address path of the last observation written by `feed`.
    pub fn address_path(&self) -> &[Ax25Address] {
        self.path.as_slice()
    }

    /// Drops HDLC hunt state, any pending observation, and the last published path.
    pub fn reset(&mut self) {
        self.hdlc.reset();
        self.pending = None;
        self.path = Ax25Path::default();
    }

    fn take_frame(&mut self) -> Result<Option<(Ax25Observation, Ax25Path)>, PhyError> {
        match self.hdlc.feed(&[], &mut self.frame) {
            (_, Ok(Some(len))) => self.close_packet(len).map(Some),
            (_, Ok(None)) => Ok(None),
            (_, Err(err)) => Err(err),
        }
    }

    fn publish(
        &mut self,
        decoded: (Ax25Observation, Ax25Path),
        output: &mut [Ax25Observation],
        consumed: usize,
    ) -> (usize, Result<Option<usize>, PhyError>) {
        if output.is_empty() {
            self.pending = Some(decoded);
            return (
                consumed,
                Err(PhyError::BufferTooSmall {
                    required: 1,
                    provided: 0,
                }),
            );
        }
        let (observation, path) = decoded;
        output[0] = observation;
        self.path = path;
        self.pending = None;
        (consumed, Ok(Some(1)))
    }

    fn close_packet(&self, len: usize) -> Result<(Ax25Observation, Ax25Path), PhyError> {
        if len < 2 {
            return Err(PhyError::InvalidParameter("frame length"));
        }
        decode_ax25_with_path(&self.frame[..len - 2])
    }

    /// Consumes HDLC bits and writes at most one AX.25 observation.
    pub fn feed(
        &mut self,
        input: &[u8],
        output: &mut [Ax25Observation],
    ) -> (usize, Result<Option<usize>, PhyError>) {
        if let Some(obs) = self.pending {
            return self.publish(obs, output, 0);
        }
        match self.take_frame() {
            Ok(Some(obs)) => return self.publish(obs, output, 0),
            Ok(None) => {}
            Err(err) => return (0, Err(err)),
        }
        let (used, result) = self.hdlc.feed(input, &mut self.frame);
        match result {
            Ok(Some(len)) => match self.close_packet(len) {
                Ok(obs) => self.publish(obs, output, used),
                Err(err) => (used, Err(err)),
            },
            Ok(None) => (used, Ok(None)),
            Err(err) => (used, Err(err)),
        }
    }
}
