use crate::{HdlcDecoder, MAX_FRAME};
use sdr_dsp::PhyError;

/// Recovers one NRZI bit from consecutive sliced GMSK levels.
pub fn nrzi_bit(previous: bool, level: bool) -> u8 {
    u8::from(previous == level)
}

/// Decoded Class A AIS position-report fields from one stored frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AisObservation {
    pub message_id: u8,
    pub repeat: u8,
    pub mmsi: u32,
    pub nav_status: u8,
    pub sog_tenths: u16,
    pub longitude: i32,
    pub latitude: i32,
    pub cog_tenths: u16,
    pub heading: u16,
}

fn bit_at(bytes: &[u8], index: usize) -> Result<u8, PhyError> {
    let byte = *bytes
        .get(index / 8)
        .ok_or(PhyError::InvalidParameter("payload"))?;
    Ok((byte >> (index % 8)) & 1)
}

fn read_uint(bytes: &[u8], start: usize, width: usize) -> Result<u32, PhyError> {
    let mut value = 0u32;
    for i in 0..width {
        value = (value << 1) | u32::from(bit_at(bytes, start + i)?);
    }
    Ok(value)
}

fn read_int(bytes: &[u8], start: usize, width: usize) -> Result<i32, PhyError> {
    let raw = read_uint(bytes, start, width)?;
    let sign = 1u32 << (width - 1);
    if raw & sign != 0 {
        Ok(raw as i32 - (1i32 << width))
    } else {
        Ok(raw as i32)
    }
}

/// Parses a Class A position report from destuffed AIS payload bytes.
///
/// Field bits are read from bit 0 of each byte upward, the packing that
/// `AisReassembler` produces. This is not the octet order of the VHF link.
///
/// Only whole octets are visible here, so a 162-bit report padded to 21 octets
/// is accepted. For reassembled data, call [`AisObservation::from_bits`] with
/// [`AisReassembler::payload_bits`](crate::AisReassembler::payload_bits).
pub fn decode_payload(payload: &[u8]) -> Result<AisObservation, PhyError> {
    AisObservation::from_bits(payload, payload.len() * 8)
}

fn decode_report(payload: &[u8], message_id: u8) -> Result<AisObservation, PhyError> {
    Ok(AisObservation {
        message_id,
        repeat: read_uint(payload, 6, 2)? as u8,
        mmsi: read_uint(payload, 8, 30)?,
        nav_status: read_uint(payload, 38, 4)? as u8,
        sog_tenths: read_uint(payload, 50, 10)? as u16,
        longitude: read_int(payload, 61, 28)?,
        latitude: read_int(payload, 89, 27)?,
        cog_tenths: read_uint(payload, 116, 12)? as u16,
        heading: read_uint(payload, 128, 9)? as u16,
    })
}

impl AisObservation {
    /// Parses a position report whose length before octet padding is `bit_len`.
    ///
    /// A length under 6 bits, or beyond the octets given, is a `payload` error.
    /// Then a message type other than 1, 2 or 3 is a `message id` error, and a
    /// position report that is not 168 bits is a `payload` error.
    pub fn from_bits(payload: &[u8], bit_len: usize) -> Result<Self, PhyError> {
        if bit_len < 6 || bit_len.div_ceil(8) > payload.len() {
            return Err(PhyError::InvalidParameter("payload"));
        }
        let message_id = read_uint(payload, 0, 6)? as u8;
        if !matches!(message_id, 1..=3) {
            return Err(PhyError::InvalidParameter("message id"));
        }
        if bit_len != 168 {
            return Err(PhyError::InvalidParameter("payload"));
        }
        decode_report(payload, message_id)
    }
}

fn slice_level(sample: f32) -> Result<bool, PhyError> {
    if !sample.is_finite() {
        return Err(PhyError::InvalidParameter("sample"));
    }
    Ok(sample >= 0.0)
}

/// Streaming AIS decoder for stored 9600 GMSK symbol recordings.
///
/// Frames are expected in link order (ITU-R M.1371-5, Annex 2, 3.3.7): the
/// first field bit of each octet is its bit 7, and octets are sent low bit
/// first. The CRC covers the octets as sent.
/// A frame that fails the checksum or the octet alignment does not hide a frame
/// that starts at its closing flag. A frame that passes the checksum does, even
/// when its message is not supported.
pub struct AisDecoder {
    hdlc: HdlcDecoder,
    previous: Option<bool>,
    pending: Option<AisObservation>,
    frame: [u8; MAX_FRAME],
}

impl Default for AisDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl AisDecoder {
    /// Starts hunting with no retained observation.
    pub fn new() -> Self {
        Self {
            hdlc: HdlcDecoder::new(),
            previous: None,
            pending: None,
            frame: [0; MAX_FRAME],
        }
    }

    /// Drops NRZI state, HDLC hunt state, and any pending observation.
    pub fn reset(&mut self) {
        self.hdlc.reset();
        self.previous = None;
        self.pending = None;
    }

    fn take_symbol(&mut self, sample: f32) -> Result<Option<AisObservation>, PhyError> {
        let level = slice_level(sample)?;
        let Some(previous) = self.previous.replace(level) else {
            return Ok(None);
        };
        let bit = nrzi_bit(previous, level);
        match self.hdlc.feed(&[bit], &mut self.frame) {
            (_, Ok(Some(len))) if len >= 2 => {
                // The CRC has passed; turn link order into payload packing.
                let payload = &mut self.frame[..len - 2];
                payload.iter_mut().for_each(|b| *b = b.reverse_bits());
                let decoded = decode_payload(payload);
                self.hdlc.reset();
                decoded.map(Some)
            }
            (_, Ok(Some(_))) => {
                self.hdlc.reset();
                Err(PhyError::InvalidParameter("frame length"))
            }
            (_, Ok(None)) => Ok(None),
            (_, Err(err)) => Err(err),
        }
    }

    fn publish(
        &mut self,
        obs: AisObservation,
        output: &mut [AisObservation],
        consumed: usize,
    ) -> (usize, Result<Option<usize>, PhyError>) {
        if output.is_empty() {
            self.pending = Some(obs);
            return (
                consumed,
                Err(PhyError::BufferTooSmall {
                    required: 1,
                    provided: 0,
                }),
            );
        }
        output[0] = obs;
        self.pending = None;
        (consumed, Ok(Some(1)))
    }

    /// Consumes GMSK symbols and writes at most one observation.
    pub fn feed(
        &mut self,
        input: &[f32],
        output: &mut [AisObservation],
    ) -> (usize, Result<Option<usize>, PhyError>) {
        if let Some(obs) = self.pending {
            return self.publish(obs, output, 0);
        }
        let mut consumed = 0usize;
        while consumed < input.len() {
            consumed += 1;
            match self.take_symbol(input[consumed - 1]) {
                Ok(Some(obs)) => return self.publish(obs, output, consumed),
                Ok(None) => {}
                Err(err) => return (consumed, Err(err)),
            }
        }
        (consumed, Ok(None))
    }
}
