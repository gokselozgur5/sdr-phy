use sdr_fec::FrameParser;

const PAYLOAD: &[u8] = b"123456789";
// Length and complement, payload, and the CRC-32/ISO-HDLC check value 0xcbf43926.
const FRAME: [u8; 17] = *b"\x09\x00\xf6\xff123456789\x26\x39\xf4\xcb";
const EMPTY_FRAME: [u8; 8] = *b"\x00\x00\xff\xff\x00\x00\x00\x00";
const SENTINEL: u8 = 0xa5;

#[test]
fn every_incomplete_prefix_can_resume_or_be_discarded() {
    let mut workspace = [0; FRAME.len()];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut stream = FRAME.to_vec();
    stream.extend_from_slice(&EMPTY_FRAME);

    for cut in 0..FRAME.len() {
        let mut output = [SENTINEL; 10];
        assert_eq!(
            parser.feed(&stream[..cut], &mut output),
            (cut, Ok(None)),
            "prefix length {cut}"
        );
        assert_eq!(output, [SENTINEL; 10], "prefix length {cut}");
        assert_eq!(
            parser.feed(&stream[cut..], &mut output),
            (FRAME.len() - cut, Ok(Some(PAYLOAD.len()))),
            "resuming prefix length {cut}"
        );
        assert_eq!(&output, b"123456789\xa5", "prefix length {cut}");

        output.fill(SENTINEL);
        assert_eq!(
            parser.feed(&stream[..cut], &mut output),
            (cut, Ok(None)),
            "prefix length {cut} before reset"
        );
        assert_eq!(output, [SENTINEL; 10], "prefix length {cut} before reset");
        parser.reset();
        assert_eq!(
            parser.feed(&stream[FRAME.len()..], &mut output),
            (EMPTY_FRAME.len(), Ok(Some(0))),
            "recovering after prefix length {cut}"
        );
        assert_eq!(
            output, [SENTINEL; 10],
            "recovered after prefix length {cut}"
        );
    }
}

#[test]
fn rejects_every_single_bit_flip_and_recovers_at_the_next_boundary() {
    let mut workspace = [0; FRAME.len()];
    let mut parser = FrameParser::new(&mut workspace).unwrap();

    for frame in [FRAME.as_slice(), EMPTY_FRAME.as_slice()] {
        let boundary = frame.len();
        let mut stream = frame.to_vec();
        stream.extend_from_slice(&FRAME);
        for byte in 0..boundary {
            for bit in 0..8 {
                let case = (boundary, byte, bit);
                stream[byte] ^= 1 << bit;
                let mut output = [SENTINEL; 10];
                let (consumed, result) = parser.feed(&stream, &mut output);
                if byte < 4 {
                    assert_eq!(consumed, 4, "{case:?}");
                    assert_eq!(
                        result,
                        Err(sdr_dsp::PhyError::InvalidParameter(
                            "frame length complement"
                        )),
                        "{case:?}"
                    );
                } else {
                    assert_eq!(consumed, boundary, "{case:?}");
                    assert!(
                        matches!(result, Err(sdr_dsp::PhyError::CrcMismatch { .. })),
                        "{case:?}: {result:?}"
                    );
                }
                assert_eq!(output, [SENTINEL; 10], "{case:?}");
                assert_eq!(
                    parser.feed(&stream[boundary..], &mut output),
                    (FRAME.len(), Ok(Some(PAYLOAD.len()))),
                    "{case:?}"
                );
                assert_eq!(&output, b"123456789\xa5", "{case:?}");
                stream[byte] ^= 1 << bit;
            }
        }
    }
}

#[test]
fn rejects_inconsistent_and_oversized_lengths_at_the_header_boundary() {
    use sdr_dsp::PhyError;

    let mut workspace = [0; FRAME.len()];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    for (header, reason) in [
        ([9, 0, 0xff, 0xff], "frame length complement"),
        ([10, 0, 0xf5, 0xff], "frame length exceeds workspace"),
        ([0xff, 0xff, 0, 0], "frame length exceeds workspace"),
    ] {
        let mut tail = vec![header[3]];
        tail.extend_from_slice(&FRAME);
        let mut output = [SENTINEL; 10];

        assert_eq!(
            parser.feed(&header[..3], &mut output),
            (3, Ok(None)),
            "{header:02x?}"
        );
        assert_eq!(output, [SENTINEL; 10], "{header:02x?}");
        let (consumed, result) = parser.feed(&tail, &mut output);
        assert_eq!(
            (consumed, result),
            (1, Err(PhyError::InvalidParameter(reason))),
            "{header:02x?}"
        );
        assert_eq!(output, [SENTINEL; 10], "{header:02x?}");
        assert_eq!(
            parser.feed(&tail[consumed..], &mut output),
            (FRAME.len(), Ok(Some(PAYLOAD.len()))),
            "{header:02x?}"
        );
        assert_eq!(&output, b"123456789\xa5", "{header:02x?}");
    }
}

#[test]
fn retries_at_every_short_output_capacity_without_consuming_the_next_frame() {
    use sdr_dsp::PhyError;

    let mut workspace = [0; FRAME.len()];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut stream = FRAME.to_vec();
    stream.extend_from_slice(&FRAME);

    for provided in 0..PAYLOAD.len() {
        let mut output = [SENTINEL; 10];
        let error = PhyError::BufferTooSmall {
            required: PAYLOAD.len(),
            provided,
        };
        let (consumed, result) = parser.feed(&stream, &mut output[..provided]);
        assert_eq!(
            (consumed, result),
            (FRAME.len(), Err(error)),
            "capacity {provided}"
        );
        assert_eq!(output, [SENTINEL; 10], "capacity {provided}");

        let suffix = &stream[consumed..];
        assert_eq!(
            parser.feed(suffix, &mut output[..provided]),
            (0, Err(error)),
            "short retry at capacity {provided}"
        );
        assert_eq!(output, [SENTINEL; 10], "capacity {provided}");
        assert_eq!(
            parser.feed(suffix, &mut output[..PAYLOAD.len()]),
            (0, Ok(Some(PAYLOAD.len()))),
            "exact retry after capacity {provided}"
        );
        assert_eq!(&output, b"123456789\xa5", "capacity {provided}");

        output.fill(SENTINEL);
        assert_eq!(
            parser.feed(suffix, &mut output),
            (FRAME.len(), Ok(Some(PAYLOAD.len()))),
            "next frame after capacity {provided}"
        );
        assert_eq!(&output, b"123456789\xa5", "capacity {provided}");
    }
}
