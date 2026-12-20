/// Maximum destuffed HDLC frame length in bytes, including the FCS.
pub const MAX_FRAME: usize = 330;
const FLAG: u8 = 0x7e;
const MAX_BITS: usize = 4096;

/// Streaming HDLC decoder with bounded destuff and frame state.
pub struct HdlcDecoder {
    bits: [u8; MAX_BITS],
    nbits: usize,
    frame: [u8; MAX_FRAME],
    pending_len: Option<usize>,
    shift: u8,
    ones: u8,
    in_frame: bool,
}

impl Default for HdlcDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl HdlcDecoder {
    /// Starts hunting for a flag with no retained frame.
    pub fn new() -> Self {
        Self {
            bits: [0; MAX_BITS],
            nbits: 0,
            frame: [0; MAX_FRAME],
            pending_len: None,
            shift: 0,
            ones: 0,
            in_frame: false,
        }
    }

    /// Drops a partial frame and any verified bytes waiting for output.
    pub fn reset(&mut self) {
        self.nbits = 0;
        self.pending_len = None;
        self.shift = 0;
        self.ones = 0;
        self.in_frame = false;
    }
}

use sdr_dsp::PhyError;

/// CRC-16/X.25 frame-check value used by HDLC, AX.25 and AIS.
pub fn crc16_hdlc(bytes: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for &byte in bytes {
        crc ^= u16::from(byte);
        for _ in 0..8 {
            let mask = 0u16.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0x8408 & mask);
        }
    }
    !crc
}

fn fcs_ok(frame: &[u8]) -> Result<(), PhyError> {
    if frame.len() < 2 {
        return Err(PhyError::InvalidParameter("frame length"));
    }
    let split = frame.len() - 2;
    let expected = u16::from_le_bytes([frame[split], frame[split + 1]]);
    let computed = crc16_hdlc(&frame[..split]);
    if computed != expected {
        return Err(PhyError::CrcMismatch {
            expected: u32::from(expected),
            computed: u32::from(computed),
        });
    }
    Ok(())
}
