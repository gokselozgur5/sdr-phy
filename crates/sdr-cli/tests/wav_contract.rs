use sdr_cli::wav::{WavError, WavReader};
use sdr_dsp::Iq32;
use std::fs::{self, OpenOptions};
use std::path::PathBuf;

/// A 44-byte header and the stereo frames (1, -1) and (2, -2).
const WAV: [u8; 52] = *b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x08\0\0\0\x01\0\xff\xff\x02\0\xfe\xff";

fn fixture_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("sdr-cli-428-{name}-{}", std::process::id()))
}

/// Opens the fixture and then cuts it to `frames` whole frames.
fn open_then_cut(name: &str, frames: u64) -> (WavReader, u64, PathBuf) {
    let path = fixture_path(name);
    fs::write(&path, WAV).expect("write fixture");
    let reader = WavReader::open(&path, 8).expect("open fixture");
    let offset = reader.offset();
    assert_eq!(offset, 44);
    OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("reopen fixture")
        .set_len(44 + 4 * frames)
        .expect("cut fixture");
    (reader, offset, path)
}

#[test]
fn a_cut_before_the_first_frame_fails_on_every_call() {
    let (mut reader, start, path) = open_then_cut("first", 0);
    let sentinel = Iq32 { re: 7.0, im: -7.0 };
    let mut output = [sentinel];

    for call in 1..=2 {
        match reader.read(1, &mut output) {
            Err(WavError::TruncatedChunk { offset }) => assert_eq!(offset, start),
            other => panic!("call {call}: expected truncated chunk, got {other:?}"),
        }
    }
    assert_eq!(output[0], sentinel);
    fs::remove_file(path).expect("remove fixture");
}

#[test]
fn an_owed_error_waits_for_a_call_that_can_take_frames() {
    let (mut reader, start, path) = open_then_cut("owed", 1);
    let sentinel = Iq32 { re: 7.0, im: -7.0 };
    let mut output = [sentinel; 2];

    assert_eq!(reader.read(2, &mut output).expect("first frame"), 1);
    let first = Iq32 {
        re: 1.0 / 32768.0,
        im: -1.0 / 32768.0,
    };
    assert_eq!(output[0], first);
    assert_eq!(reader.read(0, &mut []).expect("zero count"), 0);
    match reader.read(2, &mut output[1..]) {
        Err(WavError::BufferTooSmall { required, provided }) => {
            assert_eq!((required, provided), (2, 1));
        }
        other => panic!("expected short output, got {other:?}"),
    }
    for call in 4..=5 {
        match reader.read(1, &mut output[1..]) {
            Err(WavError::TruncatedChunk { offset }) => assert_eq!(offset, start + 4),
            other => panic!("call {call}: expected truncated chunk, got {other:?}"),
        }
    }
    assert_eq!(output[1], sentinel);
    fs::remove_file(path).expect("remove fixture");
}

#[test]
fn zero_chunk_size_is_refused() {
    let path = fixture_path("chunk");
    fs::write(&path, WAV).expect("write fixture");
    let opened = WavReader::open(&path, 0);
    fs::remove_file(path).expect("remove fixture");

    match opened {
        Err(WavError::InvalidParameter("chunk_bytes")) => {}
        other => panic!("expected invalid chunk size, got {other:?}"),
    }
}
