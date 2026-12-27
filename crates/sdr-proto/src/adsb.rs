use sdr_dsp::PhyError;

const CRC24_POLY: u32 = 0x00ff_f409;
/// Magnitude samples per microsecond in stored 1090ES pulse windows.
pub const SAMPLES_PER_US: usize = 2;
const PREAMBLE_SAMPLES: usize = 16;
const PREAMBLE_PULSES: [usize; 4] = [0, 2, 7, 9];
const MAX_SAMPLES: usize = PREAMBLE_SAMPLES + 224;
const DEFAULT_THRESHOLD: f32 = 0.5;

/// Streaming 1090ES decoder with bounded pulse-window state.
///
/// The input is a linear magnitude. A sample at or above the pulse threshold
/// is a pulse; half of the expected pulse level is a suitable threshold.
pub struct AdsbDecoder {
    buf: [f32; MAX_SAMPLES],
    filled: usize,
    threshold: f32,
    pending: Option<AdsbObservation>,
}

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
///
/// Only the downlink formats 11, 17 and 18 are published: they carry the
/// aircraft address in octets 1 to 3 under a plain parity field. The other
/// formats hold different fields there or overlay the address on the parity,
/// so they are refused once the checksum has passed. This includes the
/// all-zero frame, which has a zero remainder and format 0.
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
    if !matches!(downlink_format, 11 | 17 | 18) {
        return Err(PhyError::InvalidParameter("downlink format"));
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

fn chip_high(sample: f32, threshold: f32) -> Result<bool, PhyError> {
    if !sample.is_finite() {
        return Err(PhyError::InvalidParameter("sample"));
    }
    Ok(sample >= threshold)
}

/// Returns true when a 16-sample window matches the 8 us preamble pulses.
///
/// A sample of at least 0.5 counts as a pulse.
pub fn preamble_at(window: &[f32]) -> Result<bool, PhyError> {
    preamble_with(window, DEFAULT_THRESHOLD)
}

fn preamble_with(window: &[f32], threshold: f32) -> Result<bool, PhyError> {
    if window.len() < PREAMBLE_SAMPLES {
        return Err(PhyError::InvalidParameter("pulse window"));
    }
    for (i, &sample) in window[..PREAMBLE_SAMPLES].iter().enumerate() {
        if chip_high(sample, threshold)? != PREAMBLE_PULSES.contains(&i) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Slices PPM bit pairs into `nbytes` Mode S bytes.
///
/// A sample of at least 0.5 counts as a pulse.
pub fn ppm_bytes(samples: &[f32], nbytes: usize, out: &mut [u8]) -> Result<(), PhyError> {
    ppm_with(samples, nbytes, out, DEFAULT_THRESHOLD)
}

fn ppm_with(
    samples: &[f32],
    nbytes: usize,
    out: &mut [u8],
    threshold: f32,
) -> Result<(), PhyError> {
    if samples.len() < nbytes * 16 || out.len() < nbytes {
        return Err(PhyError::InvalidParameter("pulse window"));
    }
    for (i, slot) in out.iter_mut().enumerate().take(nbytes) {
        let mut byte = 0u8;
        for bit in 0..8 {
            let base = (i * 8 + bit) * 2;
            byte = (byte << 1)
                | match (
                    chip_high(samples[base], threshold)?,
                    chip_high(samples[base + 1], threshold)?,
                ) {
                    (true, false) => 1,
                    (false, true) => 0,
                    _ => return Err(PhyError::InvalidParameter("pulse window")),
                };
        }
        *slot = byte;
    }
    Ok(())
}

impl Default for AdsbDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl AdsbDecoder {
    /// Starts empty with a pulse threshold of 0.5.
    pub fn new() -> Self {
        Self {
            buf: [0.0; MAX_SAMPLES],
            filled: 0,
            threshold: DEFAULT_THRESHOLD,
            pending: None,
        }
    }

    /// Starts empty with a caller-set pulse threshold, kept across `reset`.
    ///
    /// The threshold must be finite and above zero.
    pub fn with_threshold(threshold: f32) -> Result<Self, PhyError> {
        if !threshold.is_finite() || threshold <= 0.0 {
            return Err(PhyError::InvalidParameter("threshold"));
        }
        Ok(Self {
            threshold,
            ..Self::new()
        })
    }

    /// Drops buffered samples and any observation waiting for output.
    pub fn reset(&mut self) {
        self.filled = 0;
        self.pending = None;
    }

    fn drop_prefix(&mut self, n: usize) {
        self.buf.copy_within(n..self.filled, 0);
        self.filled -= n;
    }

    fn try_frame(&mut self) -> Result<Option<AdsbObservation>, PhyError> {
        while self.filled >= PREAMBLE_SAMPLES {
            match preamble_with(&self.buf[..self.filled], self.threshold) {
                Ok(true) => break,
                Ok(false) => self.drop_prefix(1),
                Err(err) => {
                    self.drop_prefix(1);
                    return Err(err);
                }
            }
        }
        if self.filled < PREAMBLE_SAMPLES + 16 {
            return Ok(None);
        }
        let mut first = [0u8; 1];
        if let Err(err) = ppm_with(&self.buf[PREAMBLE_SAMPLES..], 1, &mut first, self.threshold) {
            self.drop_prefix(1);
            return Err(err);
        }
        let nbytes = if first[0] >> 3 >= 16 { 14 } else { 7 };
        let need = PREAMBLE_SAMPLES + nbytes * 16;
        if self.filled < need {
            return Ok(None);
        }
        let mut frame = [0u8; 14];
        if let Err(err) = ppm_with(
            &self.buf[PREAMBLE_SAMPLES..],
            nbytes,
            &mut frame,
            self.threshold,
        ) {
            self.drop_prefix(1);
            return Err(err);
        }
        match decode_frame(&frame[..nbytes]) {
            Ok(obs) => {
                self.drop_prefix(need);
                Ok(Some(obs))
            }
            Err(err) => {
                self.drop_prefix(1);
                Err(err)
            }
        }
    }

    /// Consumes samples and writes at most one observation.
    ///
    /// A failed candidate costs one sample, so a frame that starts inside it
    /// is still found. After an error call again, with an empty slice if the
    /// input is used up, until the result is `Ok(None)`.
    pub fn feed(
        &mut self,
        input: &[f32],
        output: &mut [AdsbObservation],
    ) -> (usize, Result<Option<usize>, PhyError>) {
        if let Some(obs) = self.pending {
            return self.publish(obs, output, 0);
        }
        let mut consumed = 0usize;
        loop {
            match self.try_frame() {
                Ok(Some(obs)) => return self.publish(obs, output, consumed),
                Ok(None) => {
                    if consumed == input.len() {
                        return (consumed, Ok(None));
                    }
                    if self.filled == MAX_SAMPLES {
                        self.drop_prefix(1);
                    }
                    self.buf[self.filled] = input[consumed];
                    self.filled += 1;
                    consumed += 1;
                }
                Err(err) => return (consumed, Err(err)),
            }
        }
    }

    /// Reports the frames still retained once the input has ended.
    ///
    /// Call this after the last `feed`, and again after every result, errors
    /// included, until it returns `Ok(None)`; the decoder is then empty. A cut
    /// frame stops waiting for more samples, so a complete frame behind it is
    /// still found. An observation that does not fit in `output` is kept.
    pub fn finish(&mut self, output: &mut [AdsbObservation]) -> Result<Option<usize>, PhyError> {
        if let Some(obs) = self.pending {
            return self.publish(obs, output, 0).1;
        }
        loop {
            match self.try_frame()? {
                Some(obs) => return self.publish(obs, output, 0).1,
                None if self.filled == 0 => return Ok(None),
                None => self.drop_prefix(1),
            }
        }
    }

    fn publish(
        &mut self,
        obs: AdsbObservation,
        output: &mut [AdsbObservation],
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
}
