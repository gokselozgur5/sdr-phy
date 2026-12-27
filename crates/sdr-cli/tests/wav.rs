use sdr_cli::wav::{WavError, WavReader};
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

fn open_error(name: &str, bytes: &[u8]) -> WavError {
    let path = write_fixture(name, bytes);
    let error = WavReader::open(&path, 8).expect_err("reject fixture");
    let _ = fs::remove_file(path);
    error
}

fn chunk_payload(bytes: &[u8], id: &[u8; 4]) -> usize {
    bytes
        .windows(4)
        .position(|window| window == id)
        .expect("chunk id")
        + 8
}

#[test]
fn rejects_unsupported_truncated_and_misaligned_wav() {
    let mut mono = stereo_pcm(&[(0, 0)]);
    let channels_at = chunk_payload(&mono, b"fmt ") + 2;
    mono[channels_at] = 1;
    match open_error("mono", &mono) {
        WavError::UnsupportedFormat("channels") => {}
        other => panic!("expected unsupported channels, got {other:?}"),
    }

    let good = stereo_pcm(&[(1, -1)]);
    match open_error("trunc", &good[..good.len() - 3]) {
        WavError::TruncatedChunk { .. } => {}
        other => panic!("expected truncated chunk, got {other:?}"),
    }

    let mut odd = stereo_pcm(&[(1, -1)]);
    let size_at = chunk_payload(&odd, b"data") - 4;
    odd[size_at..size_at + 4].copy_from_slice(&6u32.to_le_bytes());
    odd.extend_from_slice(&[0, 0]);
    let riff_size = (odd.len() - 8) as u32;
    odd[4..8].copy_from_slice(&riff_size.to_le_bytes());
    match open_error("align", &odd) {
        WavError::MisalignedFrame { data_bytes: 6 } => {}
        other => panic!("expected misaligned frame, got {other:?}"),
    }
}

#[test]
fn short_output_preserves_wav_stream_state() {
    let bytes = stereo_pcm(&[(-32768, 32767), (32767, -32768)]);
    let path = write_fixture("short", &bytes);
    let mut reader = WavReader::open(&path, 8).expect("open fixture");
    let start = reader.offset();
    let mut output = [Iq32::default(); 2];

    match reader.read(2, &mut output[..1]) {
        Err(WavError::BufferTooSmall {
            required: 2,
            provided: 1,
        }) => {}
        other => panic!("expected short buffer, got {other:?}"),
    }
    assert_eq!(reader.offset(), start);
    assert_eq!(reader.read(2, &mut output).expect("retry"), 2);
    assert_eq!(
        output[0],
        Iq32 {
            re: -1.0,
            im: 32767.0 / 32768.0,
        }
    );
    assert_eq!(
        output[1],
        Iq32 {
            re: 32767.0 / 32768.0,
            im: -1.0,
        }
    );
    let _ = fs::remove_file(path);
}

#[test]
fn reports_frames_before_truncated_chunk() {
    let path = write_fixture("cut", &stereo_pcm(&[(1, -1), (2, -2)]));
    let mut reader = WavReader::open(&path, 8).expect("open fixture");
    let start = reader.offset();
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("reopen");
    file.set_len(start + 4).expect("cut fixture");
    let sentinel = Iq32 { re: 9.0, im: 9.0 };
    let mut output = [sentinel; 2];

    assert_eq!(reader.read(2, &mut output).expect("partial read"), 1);
    let first = Iq32 {
        re: 1.0 / 32768.0,
        im: -1.0 / 32768.0,
    };
    assert_eq!(output, [first, sentinel]);
    match reader.read(1, &mut output[1..]) {
        Err(WavError::TruncatedChunk { offset }) => assert_eq!(offset, start + 4),
        other => panic!("expected truncated chunk, got {other:?}"),
    }
    let _ = fs::remove_file(path);
}

#[test]
fn resumes_a_frame_cut_in_the_middle() {
    let bytes = stereo_pcm(&[(1, -1), (2, -2), (3, -3), (4, -4)]);
    let path = write_fixture("resume", &bytes);
    let mut reader = WavReader::open(&path, 8).expect("open fixture");
    let start = reader.offset();
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("reopen");
    file.set_len(start + 6).expect("cut fixture");
    let frame = |k: u8| Iq32 {
        re: f32::from(k) / 32768.0,
        im: -f32::from(k) / 32768.0,
    };
    let mut output = [Iq32 { re: 9.0, im: 9.0 }; 4];

    assert_eq!(reader.read(4, &mut output).expect("partial read"), 1);
    assert_eq!(output[0], frame(1));
    match reader.read(4, &mut output) {
        Err(WavError::TruncatedChunk { offset }) => assert_eq!(offset, start + 6),
        other => panic!("expected truncated chunk, got {other:?}"),
    }
    fs::write(&path, &bytes).expect("restore fixture");
    for k in 2..=4 {
        assert_eq!(reader.read(1, &mut output).expect("resumed read"), 1);
        assert_eq!(output[0], frame(k));
    }
    assert_eq!(reader.read(1, &mut output).expect("eof"), 0);
    let _ = fs::remove_file(path);
}

fn fmt_payload(format: u16, bits: u16, block_align: u16) -> Vec<u8> {
    let rate = [48_000u32, 192_000].map(u32::to_le_bytes).concat();
    let head = [format, 2].map(u16::to_le_bytes).concat();
    let tail = [block_align, bits].map(u16::to_le_bytes).concat();
    [head, rate, tail].concat()
}

fn riff(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut body = b"WAVE".to_vec();
    for &(id, payload) in chunks {
        push_chunk(&mut body, id, payload);
    }
    let mut file = Vec::new();
    push_chunk(&mut file, b"RIFF", &body);
    file
}

#[test]
fn malformed_headers_are_rejected() {
    use WavError::{TruncatedChunk, UnsupportedFormat as Unsupported};
    let fmt = fmt_payload(1, 16, 4);
    let (one, two) = ([1u8; 4], [2u8; 8]);
    let good = riff(&[(b"fmt ", &fmt), (b"data", &one)]);
    let patched = |at: usize, new: &[u8]| {
        let mut bytes = good.clone();
        bytes[at..at + new.len()].copy_from_slice(new);
        bytes
    };
    let cut = |offset| TruncatedChunk { offset };
    let mut other = fmt.clone();
    other[4] ^= 1;
    let past_end = (good.len() as u32 - 7).to_le_bytes();
    let mut rows = vec![
        ("short-file", good[..11].to_vec(), cut(0)),
        ("riff-tag", patched(0, b"RIFX"), Unsupported("container")),
        ("wave-tag", patched(8, b"WAVX"), Unsupported("container")),
        ("riff-small", patched(4, &3u32.to_le_bytes()), cut(0)),
        ("riff-large", patched(4, &past_end), cut(0)),
        ("chunk-past-end", patched(40, &8u32.to_le_bytes()), cut(36)),
        (
            "two-data",
            riff(&[(b"fmt ", &fmt), (b"data", &one), (b"data", &two)]),
            Unsupported("data"),
        ),
        (
            "two-fmt",
            riff(&[(b"fmt ", &fmt), (b"fmt ", &other), (b"data", &one)]),
            Unsupported("fmt"),
        ),
        (
            "two-fmt-short",
            riff(&[(b"fmt ", &fmt), (b"fmt ", &other[..14]), (b"data", &one)]),
            Unsupported("fmt"),
        ),
        (
            "fmt-short",
            riff(&[(b"fmt ", &fmt[..14]), (b"data", &one)]),
            cut(20),
        ),
        ("no-fmt", riff(&[(b"data", &one)]), Unsupported("fmt")),
        ("no-data", riff(&[(b"fmt ", &fmt)]), Unsupported("data")),
    ];
    let layouts = [
        ("format-tag", fmt_payload(3, 16, 4), "pcm"),
        ("bit-depth", fmt_payload(1, 8, 4), "layout"),
        ("block-align", fmt_payload(1, 16, 2), "layout"),
    ];
    for (name, fmt, reason) in layouts {
        let bytes = riff(&[(b"fmt ", &fmt), (b"data", &one)]);
        rows.push((name, bytes, Unsupported(reason)));
    }
    let stray_names = [
        "stray-1", "stray-2", "stray-3", "stray-4", "stray-5", "stray-6", "stray-7",
    ];
    for (extra, name) in (1..).zip(stray_names) {
        let mut bytes = good.clone();
        bytes.resize(good.len() + extra, 0);
        let size = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        rows.push((name, bytes, cut(good.len() as u64)));
    }
    let mut no_pad = good.clone();
    no_pad.extend_from_slice(b"JUNK\x01\0\0\0\x01");
    let size = (no_pad.len() - 8) as u32;
    no_pad[4..8].copy_from_slice(&size.to_le_bytes());
    rows.push(("no-final-pad", no_pad, cut(58)));
    for (name, bytes, expected) in rows {
        let error = open_error(name, &bytes);
        assert_eq!(format!("{error:?}"), format!("{expected:?}"), "{name}");
    }
}
