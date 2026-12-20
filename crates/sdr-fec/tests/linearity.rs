use sdr_fec::FrameParser;

const FRAME: [u8; 17] = *b"\x09\x00\xf6\xff123456789\x26\x39\xf4\xcb";
const HOSTILE: [u8; 16] = [
    0x09, 0x00, 0xf6, 0xfe, 0x00, 0x00, 0xff, 0xfe, 0xff, 0xff, 0x00, 0x00, 0x0a, 0x00, 0xf5, 0xff,
];

fn repeated(copies: usize) -> Vec<u8> {
    HOSTILE.repeat(copies)
}

fn drain_visits(stream: &[u8]) -> usize {
    let mut workspace = [0; FRAME.len()];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0xa5; 9];
    let mut offset = 0;
    let mut visits = 0;
    while offset < stream.len() {
        let rest = &stream[offset..];
        let (consumed, examined, result) = parser.feed_with_visits(rest, &mut output);
        assert!(
            consumed > 0 && examined >= consumed && result.is_err(),
            "first failing input at {offset}: {rest:02x?} ({result:?})"
        );
        visits += examined;
        offset += consumed;
        assert_eq!(output, [0xa5; 9], "first failing input at {offset}");
    }
    visits
}

#[test]
fn counts_linear_byte_visits_while_doubling_near_match_headers() {
    let small = repeated(16);
    let large = repeated(32);
    let visits_small = drain_visits(&small);
    let visits_large = drain_visits(&large);
    assert_eq!(
        visits_small,
        small.len(),
        "first failing input: {small:02x?}"
    );
    assert_eq!(
        visits_large,
        large.len(),
        "first failing input: {large:02x?}"
    );
    assert_eq!(visits_large, visits_small * 2);
}

#[test]
fn decodes_valid_suffix_after_hostile_prefix_in_bounded_storage() {
    let mut stream = repeated(32);
    let mut corrupt = FRAME;
    corrupt[4] ^= 1;
    stream.extend_from_slice(&corrupt);
    stream.extend_from_slice(&FRAME);

    let mut workspace = [0; FRAME.len()];
    let storage = workspace.len();
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0xa5; 9];
    let mut offset = 0;
    let mut decoded = None;
    while offset < stream.len() {
        let rest = &stream[offset..];
        let (consumed, result) = parser.feed(rest, &mut output);
        assert!(
            consumed > 0,
            "first failing input at {offset}: {rest:02x?} ({result:?})"
        );
        offset += consumed;
        match result {
            Ok(Some(n)) => decoded = Some((n, offset)),
            Ok(None) => panic!("first failing input at {offset}: truncated {rest:02x?}"),
            Err(_) => assert_eq!(output, [0xa5; 9], "first failing input at {offset}"),
        }
    }
    assert_eq!(decoded, Some((9, stream.len())));
    assert_eq!(&output, b"123456789");
    assert_eq!(storage, FRAME.len());
}
