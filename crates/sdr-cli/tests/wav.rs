use sdr_cli::wav::WavReader;
use sdr_dsp::Iq32;
use std::fs;
use std::path::PathBuf;

fn fixture_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("sdr-cli-44-{name}-{}", std::process::id()))
}

fn write_fixture(name: &str, bytes: &[u8]) -> PathBuf {
    let path = fixture_path(name);
    fs::write(&path, bytes).expect("write fixture");
    path
}

fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if !payload.len().is_multiple_of(2) {
        out.push(0);
    }
}

fn stereo_pcm(samples: &[(i16, i16)]) -> Vec<u8> {
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&2u16.to_le_bytes());
    fmt.extend_from_slice(&48_000u32.to_le_bytes());
    fmt.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
    fmt.extend_from_slice(&4u16.to_le_bytes());
    fmt.extend_from_slice(&16u16.to_le_bytes());
    let mut data = Vec::new();
    for &(left, right) in samples {
        data.extend_from_slice(&left.to_le_bytes());
        data.extend_from_slice(&right.to_le_bytes());
    }
    let mut body = b"WAVE".to_vec();
    push_chunk(&mut body, b"JUNK", b"meta");
    push_chunk(&mut body, b"fmt ", &fmt);
    push_chunk(&mut body, b"LIST", b"INFO");
    push_chunk(&mut body, b"data", &data);
    let mut file = b"RIFF".to_vec();
    file.extend_from_slice(&(body.len() as u32).to_le_bytes());
    file.extend_from_slice(&body);
    file
}

#[test]
fn checks_channel_order_and_scaling_with_metadata_chunks() {
    let bytes = stereo_pcm(&[(-32768, 32767), (0, -32768), (32767, 0)]);
    let path = write_fixture("scale", &bytes);
    let mut reader = WavReader::open(&path, 3).expect("open fixture");
    let mut output = [Iq32::default(); 3];

    assert_eq!(reader.read(3, &mut output).expect("decode fixture"), 3);
    assert_eq!(
        output[0],
        Iq32 {
            re: -1.0,
            im: 32767.0 / 32768.0,
        }
    );
    assert_eq!(output[1], Iq32 { re: 0.0, im: -1.0 });
    assert_eq!(
        output[2],
        Iq32 {
            re: 32767.0 / 32768.0,
            im: 0.0,
        }
    );
    assert_eq!(reader.read(1, &mut output).expect("eof"), 0);
    let _ = fs::remove_file(path);
}
