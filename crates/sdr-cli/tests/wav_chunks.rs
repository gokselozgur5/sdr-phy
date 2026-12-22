use sdr_cli::wav::{WavError, WavReader};
use sdr_dsp::Iq32;
use std::fs;

fn open_fixture(name: &str, riff_size: u8) -> Result<WavReader, WavError> {
    let mut bytes = *b"RIFF\x3c\0\0\0WAVE\
        fmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0\
        JUNK\x01\0\0\0a\0\
        data\x04\0\0\0\0\x80\0\x40\
        JUNK\x01\0\0\0b\0";
    bytes[4] = riff_size;
    let path = std::env::temp_dir().join(format!("sdr-cli-126-{name}-{}", std::process::id()));
    fs::write(&path, bytes).expect("write fixture");
    let result = WavReader::open(&path, 3);
    fs::remove_file(path).expect("remove fixture");
    result
}

#[test]
fn skips_one_pad_byte_on_both_sides_of_samples() {
    let mut reader = open_fixture("padding", 60).expect("open padded WAV");
    let mut samples = [Iq32::default(); 2];

    assert_eq!(reader.offset(), 54);
    assert_eq!(reader.read(2, &mut samples).expect("read sample"), 1);
    assert_eq!(samples[0], Iq32 { re: -1.0, im: 0.5 });
    assert_eq!(reader.offset(), 58);
}

#[test]
fn rejects_data_that_extends_past_declared_riff_end() {
    // The physical file still contains all four sample bytes. RIFF ends at byte 57.
    assert!(matches!(
        open_fixture("riff-boundary", 49),
        Err(WavError::TruncatedChunk { offset: 46 })
    ));
}
