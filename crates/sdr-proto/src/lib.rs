#![forbid(unsafe_code)]

//! Telemetry protocol profiles for stored ADS-B, AIS, and AX.25 frames.

mod adsb;
mod ais;
mod ais_fragments;
mod ax25;
mod hdlc;

pub use adsb::{
    crc24, decode_frame, ppm_bytes, preamble_at, AdsbDecoder, AdsbObservation, SAMPLES_PER_US,
};
pub use ais::{decode_payload, nrzi_bit, AisDecoder, AisObservation};
pub use ais_fragments::{
    AisChannel, AisFragment, AisReassembler, AIS_FRAGMENT_TTL, AIS_GROUP_CAPACITY,
    AIS_MAX_ASSEMBLED_ARMOR, AIS_MAX_FRAGMENT_ARMOR, AIS_MAX_PAYLOAD_BYTES, AIS_MAX_SENTENCES,
};
pub use ax25::{
    decode_ax25, decode_ax25_with_path, Ax25Address, Ax25Decoder, Ax25Observation, Ax25Path,
    AX25_MAX_ADDRESSES, AX25_MAX_INFO,
};
pub use hdlc::{crc16_hdlc, HdlcDecoder, MAX_FRAME};
