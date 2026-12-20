#![forbid(unsafe_code)]

//! Telemetry protocol profiles for stored ADS-B, AIS, and AX.25 frames.

mod adsb;
mod ais;
mod hdlc;

pub use adsb::{
    crc24, decode_frame, ppm_bytes, preamble_at, AdsbDecoder, AdsbObservation, SAMPLES_PER_US,
};
pub use ais::{decode_payload, nrzi_bit, AisDecoder, AisObservation};
pub use hdlc::{crc16_hdlc, HdlcDecoder, MAX_FRAME};
