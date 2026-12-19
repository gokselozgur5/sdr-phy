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
