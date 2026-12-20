use sdr_cli::iqfile::{decode_cu8, IqFileError, IqFileReader};
use sdr_dsp::Iq32;
use std::fs;
use std::path::PathBuf;

fn fixture_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("sdr-cli-40-{name}-{}", std::process::id()))
}

fn write_fixture(name: &str, bytes: &[u8]) -> PathBuf {
    let path = fixture_path(name);
    fs::write(&path, bytes).expect("write fixture");
    path
}

#[test]
fn decodes_zero_midpoint_and_full_scale_pairs() {
    let bytes = [0, 0, 127, 128, 255, 255, 0, 255];
    let path = write_fixture("scale", &bytes);
    let mut reader = IqFileReader::open(&path, 3).expect("open fixture");
    let mut output = [Iq32::default(); 4];

    assert_eq!(reader.read(4, &mut output).expect("decode fixture"), 4);
    assert_eq!(output[0], Iq32 { re: -1.0, im: -1.0 });
    assert_eq!(
        output[1],
        Iq32 {
            re: decode_cu8(127),
            im: decode_cu8(128),
        }
    );
    assert_eq!(output[2], Iq32 { re: 1.0, im: 1.0 });
    assert_eq!(output[3], Iq32 { re: -1.0, im: 1.0 });
    assert_eq!(reader.read(1, &mut output).expect("eof"), 0);
    let _ = fs::remove_file(path);
}

#[test]
fn rejects_incomplete_final_pair_with_source_offset() {
    let bytes = [0, 255, 128];
    let path = write_fixture("odd", &bytes);
    let mut reader = IqFileReader::open(&path, 2).expect("open fixture");
    let sentinel = Iq32 { re: 9.0, im: 9.0 };
    let mut output = [sentinel; 2];

    assert_eq!(reader.read(1, &mut output).expect("complete pair"), 1);
    assert_eq!(output[0], Iq32 { re: -1.0, im: 1.0 });
    match reader.read(1, &mut output[1..]) {
        Err(IqFileError::IncompletePair { offset }) => assert_eq!(offset, 2),
        other => panic!("expected incomplete pair, got {other:?}"),
    }
    assert_eq!(output[1], sentinel);
    let _ = fs::remove_file(path);
}
