//! Offline profile decoders against externally published vectors.
//! Expected values are literals from the cited references, never decoder output.

use sdr_dsp::PhyError;
use sdr_proto::decode_frame;

/// Name, recorded input, FNV-1a 64 input hash, expectation.
type Case = (&'static str, &'static [u8], u64, fn(&[u8]) -> bool);

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn run(cases: &[Case]) {
    assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    for &(name, input, hash, matches) in cases {
        assert_eq!(fnv1a(input), hash, "altered input: {name} {input:02x?}");
        assert!(matches(input), "first failing input: {name} {input:02x?}");
    }
}

// J. Sun, The 1090 Megahertz Riddle, "ADS-B basics": DF 17, CA 5,
// ICAO 4840D6, TC 4. https://mode-s.org/1090mhz/content/ads-b/1-basics.html
const ADSB: [u8; 14] = [
    0x8d, 0x48, 0x40, 0xd6, 0x20, 0x2c, 0xc3, 0x71, 0xc3, 0x2c, 0xe0, 0x57, 0x60, 0x98,
];
const ADSB_DAMAGED: [u8; 14] = [
    0x8d, 0x48, 0x40, 0xd6, 0x20, 0x2c, 0xc3, 0x71, 0xc3, 0x2c, 0xe0, 0x57, 0x60, 0x99,
];

fn adsb_fields(input: &[u8]) -> bool {
    decode_frame(input).is_ok_and(|got| {
        (got.downlink_format, got.capability, got.icao) == (17, 5, 0x0048_40d6)
            && (got.type_code, got.parity, got.len) == (4, 0x0057_6098, 14)
            && sdr_proto::crc24(input) == 0
    })
}

fn adsb_rejected(input: &[u8]) -> bool {
    matches!(decode_frame(input), Err(PhyError::CrcMismatch { .. }))
}

const VALID: &[Case] = &[(
    "adsb identification",
    &ADSB,
    0x898f_7ac3_6e85_eb18,
    adsb_fields,
)];

const DAMAGED: &[Case] = &[(
    "adsb one bit flipped",
    &ADSB_DAMAGED,
    0x898f_7bc3_6e85_eccb,
    adsb_rejected,
)];

#[test]
fn published_vectors_match() {
    run(VALID);
}

#[test]
fn damaged_vectors_are_rejected() {
    run(DAMAGED);
}
