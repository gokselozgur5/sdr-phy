use sdr_cli::capture_slice::{read_interval, CaptureSliceError};
use sdr_cli::iqfile::IqFileReader;
use sdr_dsp::Iq32;
use std::fs;
use std::path::PathBuf;

fn fixture_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("sdr-cli-127-{name}-{}", std::process::id()))
}

fn write_ramp(name: &str, samples: u8) -> PathBuf {
    let mut bytes = Vec::new();
    for index in 0..samples {
        bytes.push(index);
        bytes.push(255 - index);
    }
    let path = fixture_path(name);
    fs::write(&path, bytes).expect("write fixture");
    path
}

fn decode_all(path: &PathBuf, samples: usize) -> Vec<Iq32> {
    let mut reader = IqFileReader::open(path, 3).expect("open fixture");
    let mut output = vec![Iq32::default(); samples];
    assert_eq!(reader.read(samples, &mut output).expect("decode"), samples);
    output
}

#[test]
fn matches_nonzero_start_and_final_partial_block() {
    let path = write_ramp("slice", 10);
    let decoded = decode_all(&path, 10);
    let sliced = read_interval(&path, 3, 5, 2).expect("interval");
    assert_eq!(sliced, decoded[3..8]);
    assert_eq!(sliced.len(), 5);
    let _ = fs::remove_file(path);
}

#[test]
fn rejects_byte_offset_overflow_and_reports_eof_sample_count() {
    let path = write_ramp("eof", 4);
    match read_interval(&path, u64::MAX, 1, 2) {
        Err(CaptureSliceError::ByteOffsetOverflow {
            start: u64::MAX,
            count: 1,
        }) => {}
        other => panic!("expected byte-offset overflow, got {other:?}"),
    }
    match read_interval(&path, 2, 4, 2) {
        Err(CaptureSliceError::IntervalBeyondEof {
            start: 2,
            count: 4,
            samples: 4,
        }) => {}
        other => panic!("expected eof sample count, got {other:?}"),
    }
    let _ = fs::remove_file(path);
}

#[test]
fn reads_complete_prefix_from_odd_length_capture() {
    let path = fixture_path("odd");
    fs::write(&path, [0, 255, 128]).expect("write fixture");
    let mut reader = IqFileReader::open(&path, 2).expect("open fixture");
    let mut decoded = [Iq32::default(); 1];
    assert_eq!(reader.read(1, &mut decoded).expect("complete pair"), 1);
    let sliced = read_interval(&path, 0, 1, 2).expect("complete prefix");
    assert_eq!(sliced, decoded);
    let _ = fs::remove_file(path);
}

#[test]
fn odd_length_file_reports_the_matching_error() {
    let path = fixture_path("odd-errors");
    fs::write(&path, [0, 255, 128, 127, 64]).expect("write fixture");
    match read_interval(&path, 0, 3, 2) {
        Err(CaptureSliceError::IncompletePair { offset: 4 }) => {}
        other => panic!("expected incomplete pair, got {other:?}"),
    }
    match read_interval(&path, 0, 100, 2) {
        Err(CaptureSliceError::IntervalBeyondEof {
            start: 0,
            count: 100,
            samples: 2,
        }) => {}
        other => panic!("expected interval beyond eof, got {other:?}"),
    }
    let _ = fs::remove_file(path);
}

#[cfg(unix)]
#[test]
fn rejects_a_fifo_without_waiting_for_a_writer() {
    let path = fixture_path("fifo");
    let _ = fs::remove_file(&path);
    let made = std::process::Command::new("mkfifo").arg(&path).status();
    assert!(made.expect("run mkfifo").success());
    let (sender, receiver) = std::sync::mpsc::channel();
    let fifo = path.clone();
    std::thread::spawn(move || sender.send(read_interval(fifo, 0, 1, 1)));
    let result = receiver.recv_timeout(std::time::Duration::from_secs(5));
    let _ = fs::remove_file(path);
    match result {
        Ok(Err(CaptureSliceError::InvalidParameter("path"))) => {}
        other => panic!("expected invalid path without blocking, got {other:?}"),
    }
}

#[test]
fn missing_capture_path_is_an_io_error() {
    match read_interval(fixture_path("missing"), 0, 1, 1) {
        Err(CaptureSliceError::Io(error)) => {
            assert_eq!(error.kind(), std::io::ErrorKind::NotFound)
        }
        other => panic!("expected io error, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn reads_a_regular_capture_through_a_symlink() {
    let target = write_ramp("link-target", 4);
    let link = fixture_path("link");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(&target, &link).expect("symlink");
    let sliced = read_interval(&link, 1, 2, 2).expect("interval");
    assert_eq!(sliced, decode_all(&target, 4)[1..3]);
    let _ = fs::remove_file(link);
    let _ = fs::remove_file(target);
}
