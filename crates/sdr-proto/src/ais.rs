use sdr_dsp::PhyError;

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

/// Parses message identity fields from destuffed AIS payload bytes.
pub fn decode_payload(payload: &[u8]) -> Result<AisObservation, PhyError> {
    if payload.len() * 8 < 38 {
        return Err(PhyError::InvalidParameter("payload"));
    }
    Ok(AisObservation {
        message_id: read_uint(payload, 0, 6)? as u8,
        repeat: read_uint(payload, 6, 2)? as u8,
        mmsi: read_uint(payload, 8, 30)?,
        nav_status: 0,
        sog_tenths: 0,
        longitude: 0,
        latitude: 0,
        cog_tenths: 0,
        heading: 0,
    })
}
