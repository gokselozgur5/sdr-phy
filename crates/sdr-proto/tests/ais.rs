use sdr_dsp::PhyError;
use sdr_proto::{decode_payload, AisDecoder, AisObservation};

const PAYLOAD: &str = "15M67FC000G?ufbE`FepT@3n00Sa";

fn armor_bits(payload: &str) -> Vec<u8> {
    let mut bits = Vec::new();
    for ch in payload.chars() {
        let mut value = ch as u8 - 48;
        if value > 40 {
            value -= 8;
        }
        for shift in (0..6).rev() {
            bits.push((value >> shift) & 1);
        }
    }
    bits
}

fn pack_lsb(bits: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8; bits.len().div_ceil(8)];
    for (i, bit) in bits.iter().enumerate() {
        bytes[i / 8] |= bit << (i % 8);
    }
    bytes
}

// On the link the first field bit of each octet is its most significant bit.
fn link_order(bits: &[u8]) -> Vec<u8> {
    pack_lsb(bits).iter().map(|b| b.reverse_bits()).collect()
}

fn crc16_x25(bytes: &[u8]) -> u16 {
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

fn stuff(bits: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut ones = 0u8;
    for &bit in bits {
        out.push(bit);
        if bit == 1 {
            ones += 1;
            if ones == 5 {
                out.push(0);
                ones = 0;
            }
        } else {
            ones = 0;
        }
    }
    out
}

fn frame_bits() -> Vec<u8> {
    let payload = link_order(&armor_bits(PAYLOAD));
    let mut frame = payload.clone();
    frame.extend_from_slice(&crc16_x25(&payload).to_le_bytes());
    let mut data = Vec::new();
    for byte in frame {
        for shift in 0..8 {
            data.push((byte >> shift) & 1);
        }
    }
    let mut bits = vec![0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
    bits.extend_from_slice(&[0, 1, 0, 1, 0, 1, 0, 1]);
    bits.extend_from_slice(&[0, 1, 1, 1, 1, 1, 1, 0]);
    bits.extend(stuff(&data));
    bits.extend_from_slice(&[0, 1, 1, 1, 1, 1, 1, 0]);
    bits
}

fn gmsk_symbols(bits: &[u8]) -> Vec<f32> {
    let mut level = 1.0f32;
    let mut symbols = vec![level];
    for &bit in bits {
        if bit == 0 {
            level = -level;
        }
        symbols.push(level);
    }
    symbols
}

fn blank() -> AisObservation {
    AisObservation {
        message_id: 0,
        repeat: 0,
        mmsi: 0,
        nav_status: 0,
        sog_tenths: 0,
        longitude: 0,
        latitude: 0,
        cog_tenths: 0,
        heading: 0,
    }
}

fn recover(symbols: &[f32]) -> AisObservation {
    let mut decoder = AisDecoder::new();
    let mut out = [blank()];
    let mut offset = 0usize;
    while offset < symbols.len() {
        let (used, result) = decoder.feed(&symbols[offset..], &mut out);
        offset += used;
        match result {
            Ok(Some(1)) => return out[0],
            Ok(None) => assert!(used > 0),
            other => panic!("unexpected {other:?} {used}"),
        }
    }
    panic!("recording produced no observation");
}

#[test]
fn published_payload_packs_168_link_order_bits() {
    let bits = armor_bits(PAYLOAD);
    assert_eq!(bits.len(), 168);
    assert_eq!(&bits[..6], &[0, 0, 0, 0, 0, 1]);
    let bytes = link_order(&bits);
    assert_eq!(bytes.len(), 21);
    assert_eq!(bytes[0], 0x04);
    assert_eq!(crc16_x25(&bytes), 0x9ac9);
    assert_eq!(crc16_x25(b"123456789"), 0x906e);
    assert_eq!(stuff(&[1, 1, 1, 1, 1, 1]), vec![1, 1, 1, 1, 1, 0, 1]);
    let symbols = gmsk_symbols(&frame_bits());
    assert!(symbols.len() > 200);
    assert!(symbols.iter().all(|sample| sample.abs() == 1.0));
    assert_eq!(recover(&symbols).mmsi, 366_053_209);
}

fn recover_next(decoder: &mut AisDecoder, symbols: &[f32], out: &mut [AisObservation]) -> usize {
    let mut offset = 0usize;
    while offset < symbols.len() {
        let (used, result) = decoder.feed(&symbols[offset..], out);
        offset += used;
        match result {
            Ok(Some(1)) => return offset,
            Ok(None) => assert!(used > 0),
            other => panic!("unexpected {other:?}"),
        }
    }
    panic!("recording produced no observation");
}

#[test]
fn message_boundaries_and_field_recovery() {
    let mut bits = frame_bits();
    bits.extend(frame_bits());
    let recording = gmsk_symbols(&bits);
    let mut decoder = AisDecoder::new();
    let mut out = [blank()];
    let used = recover_next(&mut decoder, &recording, &mut out);
    assert_eq!(out[0].message_id, 1);
    assert_eq!(out[0].repeat, 0);
    assert_eq!(out[0].mmsi, 366_053_209);
    assert_eq!(out[0].nav_status, 3);
    assert_eq!(out[0].sog_tenths, 0);
    assert_eq!(out[0].longitude, -73_404_971);
    assert_eq!(out[0].latitude, 22_681_271);
    assert_eq!(out[0].cog_tenths, 2193);
    assert_eq!(out[0].heading, 1);
    recover_next(&mut decoder, &recording[used..], &mut out);
    assert_eq!(out[0].mmsi, 366_053_209);
    assert_eq!(out[0].latitude, 22_681_271);
}

#[test]
fn consecutive_bursts_recover_without_interframe_error() {
    let mut bits = frame_bits();
    bits.extend(frame_bits());
    let recording = gmsk_symbols(&bits);
    let mut decoder = AisDecoder::new();
    let mut out = [blank()];
    let mut seen = 0usize;
    let mut offset = 0usize;
    while offset < recording.len() {
        let (used, result) = decoder.feed(&recording[offset..], &mut out);
        offset += used;
        match result {
            Ok(Some(1)) => {
                assert_eq!(out[0].mmsi, 366_053_209);
                seen += 1;
            }
            Ok(None) => assert!(used > 0),
            other => panic!("unexpected {other:?} at symbol {offset}"),
        }
    }
    assert_eq!(seen, 2);
}

fn decode_all(bits: &[u8]) -> Vec<Result<u32, PhyError>> {
    let symbols = gmsk_symbols(bits);
    let mut decoder = AisDecoder::new();
    let mut out = [blank()];
    let mut seen = Vec::new();
    let mut offset = 0usize;
    while offset < symbols.len() {
        let (used, result) = decoder.feed(&symbols[offset..], &mut out);
        assert!(used > 0);
        offset += used;
        match result {
            Ok(Some(_)) => seen.push(Ok(out[0].mmsi)),
            Ok(None) => {}
            Err(err) => seen.push(Err(err)),
        }
    }
    seen
}

#[test]
fn flag_that_closes_a_bad_frame_opens_the_next() {
    const FLAG: [u8; 8] = [0, 1, 1, 1, 1, 1, 1, 0];
    let mmsi = Ok(366_053_209);

    let stray = [&FLAG[..], &[0; 24], &frame_bits()].concat();
    let seen = decode_all(&stray);
    assert!(
        matches!(&seen[..], [Err(PhyError::CrcMismatch { .. }), obs] if *obs == mmsi),
        "stray flag: {seen:?}"
    );

    let spaced = [frame_bits(), FLAG.repeat(3), frame_bits()].concat();
    let mut seen = decode_all(&spaced);
    seen.retain(|item| !matches!(item, Err(PhyError::CrcMismatch { .. })));
    assert_eq!(seen, [mmsi, mmsi], "three flags");

    let adjacent = [frame_bits(), frame_bits()].concat();
    assert_eq!(decode_all(&adjacent), [mmsi, mmsi], "back to back");
}

#[test]
fn truncated_and_damaged_frames_leave_the_result_unchanged() {
    let symbols = gmsk_symbols(&frame_bits());
    let mut decoder = AisDecoder::new();
    let mut out = [blank()];
    out[0].mmsi = 0xa5a5_a5a5;
    let sentinel = out[0];
    assert_eq!(
        decoder.feed(&symbols[..symbols.len() - 1], &mut out),
        (symbols.len() - 1, Ok(None))
    );
    assert_eq!(out[0], sentinel);

    let mut damaged_bits = frame_bits();
    damaged_bits[40] ^= 1;
    let damaged = gmsk_symbols(&damaged_bits);
    let mut decoder = AisDecoder::new();
    let mut saw_error = false;
    let mut offset = 0usize;
    while offset < damaged.len() {
        let (used, result) = decoder.feed(&damaged[offset..], &mut out);
        offset += used;
        match result {
            Ok(Some(_)) => panic!("damaged frame published"),
            Ok(None) => assert!(used > 0),
            Err(_) => saw_error = true,
        }
    }
    assert!(saw_error);
    assert_eq!(out[0], sentinel);

    let mut decoder = AisDecoder::new();
    assert_eq!(
        decoder.feed(&symbols, &mut []),
        (
            symbols.len(),
            Err(PhyError::BufferTooSmall {
                required: 1,
                provided: 0
            })
        )
    );
    assert_eq!(decoder.feed(&[], &mut out), (0, Ok(Some(1))));
    assert_eq!(out[0].mmsi, 366_053_209);
}

#[test]
fn position_report_must_be_exactly_168_bits() {
    let mut payload = link_order(&armor_bits(PAYLOAD));
    payload.iter_mut().for_each(|b| *b = b.reverse_bits());
    assert!(decode_payload(&payload).is_ok());
    payload.push(0);
    let rejected = Err(PhyError::InvalidParameter("payload"));
    assert_eq!(AisObservation::from_bits(&payload, 169), rejected);
    assert_eq!(decode_payload(&payload), rejected);
    assert!(AisObservation::from_bits(&payload, 168).is_ok());
}

#[test]
fn long_non_position_message_reports_the_message_id() {
    let mut static_report = [0u8; 53];
    static_report[0] = 0x28;
    assert_eq!(
        decode_payload(&static_report),
        Err(PhyError::InvalidParameter("message id"))
    );
    let mut long_position_report = [0u8; 22];
    long_position_report[0] = 0x20;
    assert_eq!(
        decode_payload(&long_position_report),
        Err(PhyError::InvalidParameter("payload"))
    );
}
