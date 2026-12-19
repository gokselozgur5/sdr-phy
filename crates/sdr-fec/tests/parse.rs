use sdr_dsp::PhyError;
use sdr_fec::{encode_frame, FrameParser};

fn adjacent_frames(first: &[u8], second: &[u8]) -> (Vec<u8>, usize) {
    let mut stream = vec![0; first.len() + second.len() + 16];
    let boundary = encode_frame(first, &mut stream).unwrap();
    encode_frame(second, &mut stream[boundary..]).unwrap();
    (stream, boundary)
}

#[test]
fn recovers_adjacent_frames_at_every_partial_split() {
    let (stream, boundary) = adjacent_frames(b"abc", b"de");
    for split in 0..boundary {
        let mut workspace = [0; 11];
        let mut parser = FrameParser::new(&mut workspace).unwrap();
        let mut output = [0xa5; 4];

        assert_eq!(
            parser.feed(&stream[..split], &mut output),
            (split, Ok(None))
        );
        assert_eq!(output, [0xa5; 4]);
        assert_eq!(
            parser.feed(&stream[split..], &mut output),
            (boundary - split, Ok(Some(3)))
        );
        assert_eq!(&output, b"abc\xa5");
        assert_eq!(
            parser.feed(&stream[boundary..], &mut output),
            (stream.len() - boundary, Ok(Some(2)))
        );
        assert_eq!(&output, b"dec\xa5");
    }
}

#[test]
fn distinguishes_empty_payload_from_incomplete_input() {
    let (stream, boundary) = adjacent_frames(b"", b"");
    let mut workspace = [0; 8];
    let mut parser = FrameParser::new(&mut workspace).unwrap();

    assert_eq!(parser.feed(&stream[..7], &mut []), (7, Ok(None)));
    assert_eq!(parser.feed(&stream[7..], &mut []), (1, Ok(Some(0))));
    assert_eq!(parser.feed(&stream[boundary..], &mut []), (8, Ok(Some(0))));
}

#[test]
fn rejects_bad_lengths_as_soon_as_the_header_is_complete() {
    let (empty_frames, _) = adjacent_frames(b"", b"");
    let mut workspace = [0; 8];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0xa5];

    for (header, reason) in [
        ([0xff, 0xff, 0xff, 0xff], "frame length complement"),
        ([0xff, 0xff, 0x00, 0x00], "frame length exceeds workspace"),
    ] {
        assert_eq!(parser.feed(&header[..3], &mut output), (3, Ok(None)));
        let mut tail = vec![header[3]];
        tail.extend_from_slice(&empty_frames[..8]);
        assert_eq!(
            parser.feed(&tail, &mut output),
            (1, Err(PhyError::InvalidParameter(reason)))
        );
        assert_eq!(parser.feed(&tail[1..], &mut output), (8, Ok(Some(0))));
        assert_eq!(output, [0xa5]);
    }
}

#[test]
fn rejects_corrupt_payload_before_publishing_and_leaves_next_frame() {
    let (mut stream, boundary) = adjacent_frames(b"abc", b"de");
    stream[4] ^= 1;
    let mut workspace = [0; 11];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0xa5; 3];

    let (consumed, result) = parser.feed(&stream, &mut output);
    assert_eq!(consumed, boundary);
    assert!(matches!(result, Err(PhyError::CrcMismatch { .. })));
    assert_eq!(output, [0xa5; 3]);
    assert_eq!(
        parser.feed(&stream[consumed..], &mut output),
        (10, Ok(Some(2)))
    );
    assert_eq!(&output, b"de\xa5");
}

#[test]
fn retries_verified_payload_without_consuming_following_input() {
    let (stream, boundary) = adjacent_frames(b"abc", b"de");
    let mut workspace = [0; 11];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut short = [0xa5; 2];
    let error = PhyError::BufferTooSmall {
        required: 3,
        provided: 2,
    };

    assert_eq!(parser.feed(&stream, &mut short), (boundary, Err(error)));
    let suffix = &stream[boundary..];
    assert_eq!(parser.feed(suffix, &mut short), (0, Err(error)));
    assert_eq!(short, [0xa5; 2]);

    let mut output = [0xa5; 4];
    assert_eq!(parser.feed(suffix, &mut output), (0, Ok(Some(3))));
    assert_eq!(&output, b"abc\xa5");
    assert_eq!(parser.feed(suffix, &mut output), (10, Ok(Some(2))));
    assert_eq!(&output, b"dec\xa5");
}

#[test]
fn reset_discards_an_incomplete_frame() {
    let (stream, boundary) = adjacent_frames(b"abc", b"de");
    let mut workspace = [0; 11];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0xa5; 3];

    assert_eq!(parser.feed(&stream[..5], &mut output), (5, Ok(None)));
    parser.reset();
    assert_eq!(
        parser.feed(&stream[boundary..], &mut output),
        (10, Ok(Some(2)))
    );
    assert_eq!(&output, b"de\xa5");
}

#[test]
fn accepts_maximum_wire_length_at_exact_capacity() {
    let payload = vec![0x3c; usize::from(u16::MAX)];
    let mut encoded = vec![0; payload.len() + 8];
    let frame_len = encode_frame(&payload, &mut encoded).unwrap();
    let mut workspace = vec![0; frame_len];
    let mut output = vec![0; payload.len()];
    let mut parser = FrameParser::new(&mut workspace).unwrap();

    assert_eq!(parser.feed(&encoded[..4], &mut output), (4, Ok(None)));
    assert_eq!(
        parser.feed(&encoded[4..], &mut output),
        (frame_len - 4, Ok(Some(payload.len())))
    );
    assert_eq!(output, payload);
}

#[test]
fn rejects_workspace_smaller_than_an_empty_frame() {
    let mut workspace = [0; 7];
    assert!(matches!(
        FrameParser::new(&mut workspace),
        Err(PhyError::BufferTooSmall {
            required: 8,
            provided: 7
        })
    ));
}
