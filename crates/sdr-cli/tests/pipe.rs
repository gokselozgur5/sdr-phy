use sdr_cli::pipe::{PipeError, PipeFormat, PipeReader};
use sdr_dsp::Iq32;
use std::io::{self, Read};

/// Header layout of `dongle_info_t`: magic `RTL0`, then two big-endian `u32` fields.
/// Source: <https://github.com/osmocom/rtl-sdr/blob/master/src/rtl_tcp.c>.
const HEADER: [u8; 12] = *b"RTL0\x00\x00\x00\x05\x00\x00\x00\x1d";

/// Returns at most one byte per read, the worst possible fragmentation.
struct OneByte(std::vec::IntoIter<u8>);

impl Read for OneByte {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        match (output.first_mut(), self.0.next()) {
            (Some(slot), Some(byte)) => *slot = byte,
            _ => return Ok(0),
        }
        Ok(1)
    }
}

fn framed(samples: &[u8]) -> OneByte {
    OneByte([&HEADER, samples].concat().into_iter())
}

#[test]
fn skips_a_split_rtl_tcp_header() {
    let mut reader = PipeReader::rtl_tcp(framed(&[0x00, 0xff, 0xff, 0x00]));
    let mut output = [Iq32::default(); 8];

    assert_eq!(reader.read(&mut output).expect("framed stream"), 2);
    assert_eq!(output[0], Iq32 { re: -1.0, im: 1.0 });
    assert_eq!(output[1], Iq32 { re: 1.0, im: -1.0 });
    assert_eq!(reader.offset(), 16);
}

#[test]
fn reports_end_of_stream_inside_the_header() {
    let source = OneByte(HEADER[..11].to_vec().into_iter());
    let mut reader = PipeReader::rtl_tcp(source);
    let mut output = [Iq32::default(); 1];

    for _ in 0..2 {
        match reader.read(&mut output) {
            Err(PipeError::TruncatedHeader { pending: 11 }) => {}
            other => panic!("expected truncated header, got {other:?}"),
        }
    }
}

#[test]
fn rejects_a_wrong_magic_without_decoding_samples() {
    let mut bytes = HEADER.to_vec();
    bytes[3] = b'1';
    bytes.extend([0x00, 0xff]);
    let mut reader = PipeReader::rtl_tcp(OneByte(bytes.into_iter()));
    let mut output = [Iq32::default(); 8];

    for _ in 0..2 {
        match reader.read(&mut output) {
            Err(PipeError::BadMagic(magic)) => assert_eq!(&magic, b"RTL1"),
            other => panic!("expected bad magic, got {other:?}"),
        }
    }
    assert_eq!(reader.accepted(), 0);
}

#[test]
fn keeps_the_mid_sample_error_behind_a_one_slot_buffer() {
    let mut reader = PipeReader::rtl_tcp(framed(&[0x00, 0xff, 0xff]));
    let mut slot = [Iq32::default(); 1];

    assert_eq!(reader.read(&mut slot).expect("complete pair"), 1);
    assert_eq!(slot[0], Iq32 { re: -1.0, im: 1.0 });
    match reader.read(&mut slot) {
        Err(PipeError::TruncatedRecord {
            offset: 14,
            pending: 1,
        }) => {}
        other => panic!("expected truncated record, got {other:?}"),
    }
}

#[test]
fn reads_split_signed_records_behind_a_one_slot_buffer() {
    let bytes = vec![0x00, 0x80, 0x00, 0x40, 0x00, 0xc0, 0x00, 0x00];
    let mut reader = PipeReader::new(OneByte(bytes.into_iter()), PipeFormat::Cs16Le);
    let mut slot = [Iq32::default(); 1];

    for expected in [(-1.0, 0.5), (-0.5, 0.0)] {
        assert_eq!(reader.read(&mut slot).expect("one record"), 1);
        assert_eq!((slot[0].re, slot[0].im), expected);
    }
    assert_eq!(reader.read(&mut slot).expect("end of stream"), 0);
    assert_eq!(reader.offset(), 8);
}
