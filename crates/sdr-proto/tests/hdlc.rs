use sdr_dsp::PhyError;
use sdr_proto::{crc16_hdlc, HdlcDecoder};

fn with_fcs(payload: &[u8]) -> Vec<u8> {
    let mut frame = payload.to_vec();
    frame.extend_from_slice(&crc16_hdlc(payload).to_le_bytes());
    frame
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

#[test]
fn leading_flags_stuffed_runs_and_two_frames() {
    assert_eq!(crc16_hdlc(b"123456789"), 0x906e);
    let first = with_fcs(&[0x7e, 0xff, 0x03, 0xa5]);
    let second = with_fcs(&[0x11, 0x22, 0x7e]);
    let mut bits = Vec::new();
    push_flag(&mut bits);
    push_flag(&mut bits);
    stuff_frame(&first, &mut bits);
    push_flag(&mut bits);
    stuff_frame(&second, &mut bits);
    push_flag(&mut bits);

    let mut decoder = HdlcDecoder::new();
    let mut out = [0xa5; 16];
    let (used, result) = decoder.feed(&bits, &mut out);
    assert_eq!(result, Ok(Some(first.len())));
    assert_eq!(&out[..first.len()], first.as_slice());
    let (_, result) = decoder.feed(&bits[used..], &mut out);
    assert_eq!(result, Ok(Some(second.len())));
    assert_eq!(&out[..second.len()], second.as_slice());
}

#[test]
fn abort_and_bad_checksum_resync_to_the_next_flag() {
    let good = with_fcs(&[0x42, 0x43]);
    let mut bad = with_fcs(&[0x42, 0x43]);
    bad[3] ^= 1;
    let mut bits = vec![1, 1, 1, 1, 1, 1, 1];
    push_flag(&mut bits);
    stuff_frame(&bad, &mut bits);
    push_flag(&mut bits);
    stuff_frame(&good, &mut bits);
    push_flag(&mut bits);

    let mut decoder = HdlcDecoder::new();
    let mut out = [0xa5; 8];
    let sentinel = out;
    let (used, result) = decoder.feed(&bits, &mut out);
    assert_eq!(result, Err(PhyError::InvalidParameter("abort")));
    assert_eq!(out, sentinel);

    let (used_bad, result) = decoder.feed(&bits[used..], &mut out);
    assert!(matches!(result, Err(PhyError::CrcMismatch { .. })));
    assert_eq!(out, sentinel);

    let (_, result) = decoder.feed(&bits[used + used_bad..], &mut out);
    assert_eq!(result, Ok(Some(good.len())));
    assert_eq!(&out[..good.len()], good.as_slice());
}

#[test]
fn short_output_retains_a_verified_frame() {
    let good = with_fcs(&[0x42, 0x43]);
    let mut framed = Vec::new();
    push_flag(&mut framed);
    stuff_frame(&good, &mut framed);
    push_flag(&mut framed);

    let mut decoder = HdlcDecoder::new();
    let mut short = [0xa5; 2];
    let (consumed, result) = decoder.feed(&framed, &mut short);
    assert_eq!(
        result,
        Err(PhyError::BufferTooSmall {
            required: good.len(),
            provided: 2
        })
    );
    assert_eq!(short, [0xa5; 2]);
    let mut out = [0xa5; 8];
    assert_eq!(
        decoder.feed(&framed[consumed..], &mut out),
        (0, Ok(Some(good.len())))
    );
    assert_eq!(&out[..good.len()], good.as_slice());
}

#[test]
fn flag_across_the_bit_limit_opens_the_next_frame() {
    let good = with_fcs(&[0x42, 0x43]);
    for zeros in [4088, 4089, 4095, 4096] {
        let mut bits = Vec::new();
        push_flag(&mut bits);
        bits.resize(bits.len() + zeros, 0);
        push_flag(&mut bits);
        stuff_frame(&good, &mut bits);
        push_flag(&mut bits);

        let mut decoder = HdlcDecoder::new();
        let mut out = [0xa5; 8];
        let (used, result) = decoder.feed(&bits, &mut out);
        assert_eq!(
            result,
            Err(PhyError::InvalidParameter("frame length")),
            "{zeros}"
        );
        let (used_next, result) = decoder.feed(&bits[used..], &mut out);
        assert_eq!(result, Ok(Some(good.len())), "{zeros}");
        assert_eq!(&out[..good.len()], good.as_slice(), "{zeros}");
        assert_eq!(used + used_next, bits.len(), "{zeros}");
    }
}
