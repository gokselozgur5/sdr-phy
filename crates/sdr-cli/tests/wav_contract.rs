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
