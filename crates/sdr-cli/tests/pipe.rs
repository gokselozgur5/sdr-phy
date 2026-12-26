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

/// Returns one byte per read; `None` is one I/O error, then the script goes on.
struct Script(std::vec::IntoIter<Option<u8>>);

impl Read for Script {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        match self.0.next() {
            Some(Some(byte)) => output[0] = byte,
            Some(None) => return Err(io::ErrorKind::Other.into()),
            None => return Ok(0),
        }
        Ok(1)
    }
}

fn cu8_script<const N: usize>(script: [Option<u8>; N]) -> PipeReader<Script> {
    PipeReader::new(Script(Vec::from(script).into_iter()), PipeFormat::Cu8)
}

const TWO_THEN_ERROR: [Option<u8>; 5] = [Some(0x00), Some(0xff), Some(0xff), Some(0x00), None];

#[test]
fn returns_written_records_before_a_source_error_once() {
    let mut reader = cu8_script(TWO_THEN_ERROR);
    let mut output = [Iq32::default(); 8];

    assert_eq!(reader.read(&mut output).expect("two records"), 2);
    assert_eq!(output[0], Iq32 { re: -1.0, im: 1.0 });
    assert_eq!(output[1], Iq32 { re: 1.0, im: -1.0 });
    assert_eq!((reader.accepted(), reader.offset()), (2, 4));
    match reader.read(&mut output) {
        Err(PipeError::Io(error)) => assert_eq!(error.kind(), io::ErrorKind::Other),
        other => panic!("expected the source error, got {other:?}"),
    }
    assert_eq!(reader.accepted(), 2);
    assert_eq!(reader.read(&mut output).expect("error delivered once"), 0);
}

#[test]
fn keeps_repeating_a_truncation_found_after_records() {
    let bytes = [0x00, 0xff, 0xff, 0x00, 0x80].map(Some);
    let mut reader = cu8_script(bytes);
    let mut output = [Iq32::default(); 8];

    assert_eq!(reader.read(&mut output).expect("two records"), 2);
    for _ in 0..2 {
        match reader.read(&mut output) {
            Err(PipeError::TruncatedRecord {
                offset: 4,
                pending: 1,
            }) => {}
            other => panic!("expected truncated record, got {other:?}"),
        }
    }
}

#[test]
fn loses_no_byte_across_a_source_error() {
    let mut reader = cu8_script([Some(0x00), Some(0xff), Some(0xff), None, Some(0x00)]);
    let mut output = [Iq32::default(); 8];

    assert_eq!(reader.read(&mut output).expect("first record"), 1);
    assert!(matches!(reader.read(&mut output), Err(PipeError::Io(_))));
    assert_eq!(reader.read(&mut output).expect("second record"), 1);
    assert_eq!(output[0], Iq32 { re: 1.0, im: -1.0 });
}

#[test]
fn close_delivers_a_pending_error_once_and_a_limit_never_meets_it() {
    let mut output = [Iq32::default(); 8];
    let mut reader = cu8_script(TWO_THEN_ERROR);
    assert_eq!(reader.read(&mut output).expect("two records"), 2);
    assert!(matches!(reader.close(), Err(PipeError::Io(_))));
    assert!(reader.close().is_ok());

    let mut cancelled = cu8_script(TWO_THEN_ERROR);
    assert_eq!(cancelled.read(&mut output).expect("two records"), 2);
    cancelled.cancel();
    assert_eq!(cancelled.read(&mut output).expect("cancelled"), 0);
    assert!(matches!(cancelled.close(), Err(PipeError::Io(_))));

    let mut limited = cu8_script(TWO_THEN_ERROR);
    limited.stop_after(2);
    assert_eq!(limited.read(&mut output).expect("up to the limit"), 2);
    assert_eq!(limited.read(&mut output).expect("stopped"), 0);
    assert_eq!(limited.offset(), 4);
}
