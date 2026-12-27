use sdr_dsp::PhyError;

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

    fn open_frame(&mut self) {
        self.nbits = 0;
        self.ones = 0;
        self.in_frame = true;
        self.shift = 0;
    }

    fn hunt(&mut self) {
        self.nbits = 0;
        self.ones = 0;
        self.in_frame = false;
        self.shift = 0;
    }

    fn destuff(&mut self, stuffed: usize) -> Result<usize, PhyError> {
        let mut ones = 0u8;
        let mut current = 0u8;
        let mut bit_index = 0u8;
        let mut len = 0usize;
        for i in 0..stuffed {
            let bit = self.bits[i];
            if bit == 1 {
                ones = ones.saturating_add(1);
            } else if ones == 5 {
                ones = 0;
                continue;
            } else {
                ones = 0;
            }
            current |= bit << bit_index;
            bit_index += 1;
            if bit_index == 8 {
                if len == MAX_FRAME {
                    return Err(PhyError::InvalidParameter("frame length"));
                }
                self.frame[len] = current;
                len += 1;
                current = 0;
                bit_index = 0;
            }
        }
        if bit_index != 0 {
            return Err(PhyError::InvalidParameter("octet alignment"));
        }
        Ok(len)
    }

    fn close_frame(&mut self) -> Result<Option<usize>, PhyError> {
        if self.nbits < 8 {
            self.open_frame();
            return Ok(None);
        }
        let stuffed = self.nbits - 8;
        let closed = self.destuff(stuffed);
        self.open_frame();
        let len = closed?;
        if len == 0 {
            return Ok(None);
        }
        fcs_ok(&self.frame[..len])?;
        self.pending_len = Some(len);
        Ok(Some(len))
    }

    fn hunt_bit(&mut self, bit: u8) -> Result<Option<usize>, PhyError> {
        self.shift = (self.shift << 1) | bit;
        if bit == 1 {
            self.ones = self.ones.saturating_add(1);
            if self.ones >= 7 {
                self.hunt();
                return Err(PhyError::InvalidParameter("abort"));
            }
        } else {
            self.ones = 0;
        }
        if self.shift == FLAG {
            self.open_frame();
        }
        Ok(None)
    }

    fn take_bit(&mut self, bit: u8) -> Result<Option<usize>, PhyError> {
        if bit > 1 {
            return Err(PhyError::InvalidParameter("bit"));
        }
        if !self.in_frame {
            return self.hunt_bit(bit);
        }
        if self.nbits == MAX_BITS {
            // A flag may be part way into the buffer, so carry the search state over.
            let shift = self.bits[MAX_BITS - 7..]
                .iter()
                .fold(0u8, |s, &b| (s << 1) | b);
            let ones = self.ones;
            self.hunt();
            self.shift = shift;
            self.ones = ones;
            // The limit is what gets reported, also when this bit is a seventh one.
            let _ = self.hunt_bit(bit);
            return Err(PhyError::InvalidParameter("frame length"));
        }
        self.bits[self.nbits] = bit;
        self.nbits += 1;
        if bit == 1 {
            self.ones = self.ones.saturating_add(1);
            if self.ones >= 7 {
                self.hunt();
                return Err(PhyError::InvalidParameter("abort"));
            }
            return Ok(None);
        }
        let ones = self.ones;
        self.ones = 0;
        if ones == 6 {
            return self.close_frame();
        }
        Ok(None)
    }

    fn publish(
        &mut self,
        output: &mut [u8],
        consumed: usize,
    ) -> (usize, Result<Option<usize>, PhyError>) {
        let len = self.pending_len.unwrap_or(0);
        if output.len() < len {
            return (
                consumed,
                Err(PhyError::BufferTooSmall {
                    required: len,
                    provided: output.len(),
                }),
            );
        }
        output[..len].copy_from_slice(&self.frame[..len]);
        self.pending_len = None;
        (consumed, Ok(Some(len)))
    }

    /// Consumes bits and writes at most one verified frame, including the FCS.
    ///
    /// An oversize frame is reported once, and the search for the next flag includes the bits already seen.
    pub fn feed(
        &mut self,
        input: &[u8],
        output: &mut [u8],
    ) -> (usize, Result<Option<usize>, PhyError>) {
        if self.pending_len.is_some() {
            return self.publish(output, 0);
        }
        let mut consumed = 0usize;
        while consumed < input.len() {
            match self.take_bit(input[consumed]) {
                Ok(Some(_)) => {
                    consumed += 1;
                    return self.publish(output, consumed);
                }
                Ok(None) => consumed += 1,
                Err(err) => return (consumed + 1, Err(err)),
            }
        }
        (consumed, Ok(None))
    }
}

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
