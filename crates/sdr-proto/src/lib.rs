#![forbid(unsafe_code)]

//! Telemetry protocol profiles for stored ADS-B, AIS, and AX.25 frames.

mod adsb;

pub use adsb::{crc24, decode_frame, AdsbObservation};
