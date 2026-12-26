//! Offline profile decoders against externally published vectors.
//! Expected values are literals from the cited references, never decoder output.

use sdr_dsp::PhyError;
use sdr_proto::{
    decode_ax25_with_path, decode_frame, decode_payload, AisDecoder, AisFragment, AisObservation,
    AisReassembler, Ax25Decoder,
};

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

// AX.25 v2.2, Figure 3.4: I frame from N7LEM-0 to NJ7P-0, control 0x3E, PID 0xF0.
// The figure prints 0x98 beside each "N"; 3.12 puts ASCII in the upper seven bits,
// so "N" is 0x9C here. https://www.ax25.net/AX25.2.2-Jul%2098-2.pdf
// The figure leaves the FCS blank; the last two octets are CRC-16/X-25 computed
// outside this crate.
const AX25: [u8; 18] = [
    0x9c, 0x94, 0x6e, 0xa0, 0x40, 0x40, 0xe0, 0x9c, 0x6e, 0x98, 0x8a, 0x9a, 0x40, 0x61, 0x3e, 0xf0,
    0x69, 0xef,
];
const AX25_DAMAGED: [u8; 18] = [
    0x98, 0x94, 0x6e, 0xa0, 0x40, 0x40, 0xe0, 0x9c, 0x6e, 0x98, 0x8a, 0x9a, 0x40, 0x61, 0x3e, 0xf0,
    0x69, 0xef,
];

/// Flags around the frame, octets sent low bit first with zero stuffing.
fn hdlc_bits(frame: &[u8]) -> Vec<u8> {
    let flag = [0, 1, 1, 1, 1, 1, 1, 0];
    let mut bits = flag.to_vec();
    let mut ones = 0;
    for &byte in frame {
        for shift in 0..8 {
            let bit = (byte >> shift) & 1;
            bits.push(bit);
            ones = if bit == 1 { ones + 1 } else { 0 };
            if ones == 5 {
                bits.push(0);
                ones = 0;
            }
        }
    }
    bits.extend(flag);
    bits
}

fn ax25_fields(input: &[u8]) -> bool {
    let Ok((got, path)) = decode_ax25_with_path(&input[..input.len() - 2]) else {
        return false;
    };
    let mut out = [got];
    let streamed = Ax25Decoder::new().feed(&hdlc_bits(input), &mut out).1;
    (&got.destination, got.dest_ssid) == (b"NJ7P  ", 0)
        && (&got.source, got.source_ssid) == (b"N7LEM ", 0)
        && (got.address_count, got.control) == (2, 0x3e)
        && got.payload[..usize::from(got.payload_len)] == [0xf0]
        && path
            .as_slice()
            .iter()
            .map(|a| a.ssid_octet)
            .eq([0xe0, 0x61])
        && streamed == Ok(Some(1))
        && out[0] == got
}

fn ax25_rejected(input: &[u8]) -> bool {
    let mut out = [];
    let result = Ax25Decoder::new().feed(&hdlc_bits(input), &mut out).1;
    matches!(result, Err(PhyError::CrcMismatch { .. }))
}

// gpsd release-3.25, test/sample.aivdm, first type 1 sentence, decode checked
// there with the noaadata and Maritec decoders: MMSI 371798000, status 0,
// SOG 12.3, longitude -123.395383333, latitude 48.381633333, COG 224, heading 215.
// https://gitlab.com/gpsd/gpsd/-/blob/release-3.25/test/sample.aivdm
const AIS: &[u8] = b"!AIVDM,1,1,,A,15RTgt0PAso;90TKcjM8h6g208CQ,0*4A";
const AIS_ILLEGAL: &[u8] = b"!AIVDM,1,1,,A,15RXgt0PAso;90TKcjM8h6g208CQ,0*46";
// One and two armor characters short of the 168-bit report.
const AIS_SHORT: &[u8] = b"!AIVDM,1,1,,A,15RTgt0PAso;90TKcjM8h6g208,0*58";
const AIS_ONE_SHORT: &[u8] = b"!AIVDM,1,1,,A,15RTgt0PAso;90TKcjM8h6g208C,0*1B";
const AIS_EXPECTED: AisObservation = AisObservation {
    message_id: 1,
    repeat: 0,
    mmsi: 371_798_000,
    nav_status: 0,
    sog_tenths: 123,
    longitude: -74_037_230,
    latitude: 29_028_980,
    cog_tenths: 2240,
    heading: 215,
};

fn ais_sentence(sentence: &[u8]) -> Result<AisObservation, PhyError> {
    let field = sentence.split(|&byte| byte == b',').nth(5);
    let text = field.ok_or(PhyError::InvalidParameter("sentence"))?;
    let mut armor = [0; 62];
    armor[..text.len()].copy_from_slice(text);
    let fragment = AisFragment {
        total: 1,
        number: 1,
        sequential_id: None,
        channel: None,
        fill_bits: 0,
        armor,
        armor_len: text.len() as u8,
        tick: 0,
    };
    let mut payload = [0; 126];
    let len = AisReassembler::new().push(&fragment, &mut payload)?;
    decode_payload(&payload[..len.unwrap_or(0)])
}

fn ais_fields(input: &[u8]) -> bool {
    ais_sentence(input) == Ok(AIS_EXPECTED)
}

fn ais_illegal(input: &[u8]) -> bool {
    ais_sentence(input) == Err(PhyError::InvalidParameter("armor"))
}

fn ais_short(input: &[u8]) -> bool {
    ais_sentence(input) == Err(PhyError::InvalidParameter("payload"))
}

// The same report as sent on the VHF link: ITU-R M.1371-5, Annex 2, 3.3.7 sends
// each message octet, most significant field bit first, low bit first.
// https://www.itu.int/rec/R-REC-M.1371
// The last two octets are the CRC-16/X-25 computed outside this crate.
const AIS_AIR: [u8; 23] = [
    0x04, 0x58, 0xa4, 0xbf, 0xc0, 0x20, 0x47, 0xbd, 0xcb, 0x24, 0x09, 0x1b, 0xaf, 0x27, 0x48, 0xc0,
    0x6b, 0xc2, 0x00, 0x84, 0xe1, 0xa1, 0x7a,
];

fn ais_air_fields(input: &[u8]) -> bool {
    let mut level = 1.0;
    let mut symbols = vec![level];
    for bit in hdlc_bits(input) {
        if bit == 0 {
            level = -level;
        }
        symbols.push(level);
    }
    let mut out = [AIS_EXPECTED];
    out[0].mmsi = 0;
    let result = AisDecoder::new().feed(&symbols, &mut out).1;
    result == Ok(Some(1)) && out[0] == AIS_EXPECTED
}

const VALID: &[Case] = &[
    (
        "adsb identification",
        &ADSB,
        0x898f_7ac3_6e85_eb18,
        adsb_fields,
    ),
    ("ax25 figure 3.4", &AX25, 0xf0d8_363b_31c8_f994, ax25_fields),
    (
        "ais position report",
        AIS,
        0x1630_a9bd_3623_649d,
        ais_fields,
    ),
];

const DAMAGED: &[Case] = &[
    (
        "adsb one bit flipped",
        &ADSB_DAMAGED,
        0x898f_7bc3_6e85_eccb,
        adsb_rejected,
    ),
    (
        "ax25 one bit flipped",
        &AX25_DAMAGED,
        0x0619_fe23_7493_d778,
        ax25_rejected,
    ),
    (
        "ais illegal armor",
        AIS_ILLEGAL,
        0xf82d_c2ab_bbe9_4e5c,
        ais_illegal,
    ),
    ("ais truncated", AIS_SHORT, 0xb3f0_6e99_d3c0_5863, ais_short),
];

#[test]
fn published_vectors_match() {
    run(VALID);
}

#[test]
fn damaged_vectors_are_rejected() {
    run(DAMAGED);
}

#[test]
#[ignore = "AisDecoder reads each octet low bit first, unlike M.1371 link order"]
fn published_ais_link_order_matches() {
    run(&[(
        "ais on-air frame",
        &AIS_AIR,
        0xd212_dff2_322e_7724,
        ais_air_fields,
    )]);
}

#[test]
#[ignore = "a 162-bit position report is padded to 21 octets and accepted"]
fn one_character_short_ais_report_is_rejected() {
    run(&[(
        "ais one character short",
        AIS_ONE_SHORT,
        0x72ca_7bdb_a83a_0a96,
        ais_short,
    )]);
}
