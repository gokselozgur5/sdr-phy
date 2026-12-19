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
