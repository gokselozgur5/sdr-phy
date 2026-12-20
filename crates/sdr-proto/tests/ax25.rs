use sdr_proto::{crc16_hdlc, decode_ax25, Ax25Decoder, Ax25Observation};

fn encode_address(callsign: &[u8; 6], ssid: u8, last: bool) -> [u8; 7] {
    let mut raw = [0u8; 7];
    for i in 0..6 {
        raw[i] = callsign[i] << 1;
    }
    raw[6] = 0x60 | ((ssid & 0x0f) << 1) | u8::from(last);
    raw
}

fn ui_packet(addresses: &[[u8; 7]], info: &[u8]) -> Vec<u8> {
    let mut packet = Vec::new();
    for address in addresses {
        packet.extend_from_slice(address);
    }
    packet.push(0x03);
    packet.push(0xf0);
    packet.extend_from_slice(info);
    packet
}

fn with_fcs(packet: &[u8]) -> Vec<u8> {
    let mut frame = packet.to_vec();
    frame.extend_from_slice(&crc16_hdlc(packet).to_le_bytes());
    frame
}

#[test]
fn stored_ui_packet_appends_little_endian_fcs() {
    let dest = encode_address(b"APZ001", 0, false);
    let src = encode_address(b"N0CALL", 7, true);
    assert_eq!(dest[0], b'A' << 1);
    assert_eq!(src[6] & 1, 1);
    let packet = ui_packet(&[dest, src], b">1200");
    let frame = with_fcs(&packet);
    assert_eq!(frame.len(), packet.len() + 2);
    assert_eq!(&frame[packet.len()..], crc16_hdlc(&packet).to_le_bytes());
}

fn push_flag(bits: &mut Vec<u8>) {
    bits.extend_from_slice(&[0, 1, 1, 1, 1, 1, 1, 0]);
}

fn stuff_frame(frame: &[u8], bits: &mut Vec<u8>) {
    let mut ones = 0u8;
    for &byte in frame {
        for i in 0..8 {
            let bit = (byte >> i) & 1;
            bits.push(bit);
            if bit == 1 {
                ones += 1;
                if ones == 5 {
                    bits.push(0);
                    ones = 0;
                }
            } else {
                ones = 0;
            }
        }
    }
}

fn framed_bits(packet: &[u8]) -> Vec<u8> {
    let mut bits = Vec::new();
    push_flag(&mut bits);
    stuff_frame(&with_fcs(packet), &mut bits);
    push_flag(&mut bits);
    bits
}

fn blank() -> Ax25Observation {
    Ax25Observation {
        destination: [0; 6],
        dest_ssid: 0,
        source: [0; 6],
        source_ssid: 0,
        address_count: 0,
        control: 0,
        payload_len: 0,
        payload: [0; 257],
    }
}

fn recover(bits: &[u8]) -> (usize, Ax25Observation) {
    let mut decoder = Ax25Decoder::new();
    let mut out = [blank()];
    let mut offset = 0usize;
    while offset < bits.len() {
        let (used, result) = decoder.feed(&bits[offset..], &mut out);
        offset += used;
        match result {
            Ok(Some(1)) => return (offset, out[0]),
            Ok(None) => assert!(used > 0),
            other => panic!("unexpected {other:?}"),
        }
    }
    panic!("vector produced no observation");
}

#[test]
fn rate_1200_fixture_recovers_addresses_and_payload() {
    let dest = encode_address(b"APZ001", 0, false);
    let src = encode_address(b"N0CALL", 7, true);
    let packet = ui_packet(&[dest, src], b">1200");
    let parsed = decode_ax25(&packet).expect("1200 packet");
    assert_eq!(&parsed.destination, b"APZ001");
    assert_eq!(parsed.dest_ssid, 0);
    assert_eq!(&parsed.source, b"N0CALL");
    assert_eq!(parsed.source_ssid, 7);
    assert_eq!(parsed.address_count, 2);
    assert_eq!(parsed.control, 0x03);
    assert_eq!(&parsed.payload[..parsed.payload_len as usize], b"\xf0>1200");
    let (_, streamed) = recover(&framed_bits(&packet));
    assert_eq!(streamed, parsed);
}

#[test]
fn rate_9600_fixture_honors_address_extension() {
    let dest = encode_address(b"CQ    ", 0, false);
    let src = encode_address(b"SAT001", 0, false);
    let digi = encode_address(b"RELAY ", 1, true);
    assert_eq!(src[6] & 1, 0);
    assert_eq!(digi[6] & 1, 1);
    let packet = ui_packet(&[dest, src, digi], b"9600");
    let parsed = decode_ax25(&packet).expect("9600 packet");
    assert_eq!(&parsed.destination, b"CQ    ");
    assert_eq!(&parsed.source, b"SAT001");
    assert_eq!(parsed.address_count, 3);
    assert_eq!(&parsed.payload[..parsed.payload_len as usize], b"\xf09600");
    let (_, streamed) = recover(&framed_bits(&packet));
    assert_eq!(streamed.address_count, 3);
    assert_eq!(streamed, parsed);
}

fn feed_until_err(decoder: &mut Ax25Decoder, bits: &[u8], out: &mut [Ax25Observation]) -> usize {
    let mut offset = 0usize;
    while offset < bits.len() {
        let (used, result) = decoder.feed(&bits[offset..], out);
        offset += used;
        match result {
            Err(_) => return offset,
            Ok(None) => assert!(used > 0),
            Ok(Some(_)) => panic!("rejected packet published"),
        }
    }
    panic!("vector produced no error");
}

fn recover_next(decoder: &mut Ax25Decoder, bits: &[u8], out: &mut [Ax25Observation]) -> usize {
    let mut offset = 0usize;
    while offset < bits.len() {
        let (used, result) = decoder.feed(&bits[offset..], out);
        offset += used;
        match result {
            Ok(Some(1)) => return offset,
            Ok(None) => assert!(used > 0),
            other => panic!("unexpected {other:?}"),
        }
    }
    panic!("vector produced no observation");
}

#[test]
fn excess_addresses_and_truncated_control_keep_the_next_packet() {
    let dest = encode_address(b"APZ001", 0, false);
    let src = encode_address(b"N0CALL", 7, true);
    let good = ui_packet(&[dest, src], b">1200");
    let mut too_many = Vec::new();
    for i in 0..11 {
        too_many.extend_from_slice(&encode_address(b"WIDE1 ", i, false));
    }
    too_many.extend_from_slice(&[0x03, 0xf0]);
    let truncated = {
        let mut packet = Vec::new();
        packet.extend_from_slice(&encode_address(b"APZ001", 0, false));
        packet.extend_from_slice(&encode_address(b"N0CALL", 7, true));
        packet
    };
    let mut bits = framed_bits(&too_many);
    bits.extend(framed_bits(&truncated));
    bits.extend(framed_bits(&good));
    let mut decoder = Ax25Decoder::new();
    let mut out = [blank()];
    out[0].control = 0xa5;
    let sentinel = out[0];
    let used_many = feed_until_err(&mut decoder, &bits, &mut out);
    assert_eq!(out[0], sentinel);
    let used_trunc = feed_until_err(&mut decoder, &bits[used_many..], &mut out);
    assert_eq!(out[0], sentinel);
    recover_next(&mut decoder, &bits[used_many + used_trunc..], &mut out);
    assert_eq!(&out[0].source, b"N0CALL");
    assert_eq!(&out[0].payload[..out[0].payload_len as usize], b"\xf0>1200");
}

#[test]
fn short_output_retains_a_verified_ax25_observation() {
    let dest = encode_address(b"APZ001", 0, false);
    let src = encode_address(b"N0CALL", 7, true);
    let bits = framed_bits(&ui_packet(&[dest, src], b">1200"));
    let mut decoder = Ax25Decoder::new();
    let (consumed, result) = decoder.feed(&bits, &mut []);
    assert_eq!(
        result,
        Err(sdr_dsp::PhyError::BufferTooSmall {
            required: 1,
            provided: 0
        })
    );
    let mut out = [blank()];
    assert_eq!(decoder.feed(&bits[consumed..], &mut out), (0, Ok(Some(1))));
    assert_eq!(&out[0].destination, b"APZ001");
    assert_eq!(&out[0].payload[..out[0].payload_len as usize], b"\xf0>1200");
}
