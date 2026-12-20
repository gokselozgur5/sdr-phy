use sdr_fec::FrameParser;

const FRAME: [u8; 17] = *b"\x09\x00\xf6\xff123456789\x26\x39\xf4\xcb";
const NEAR_MATCHES: [u8; 16] = [
    0x09, 0x00, 0xf6, 0xfe, 0x00, 0x00, 0xff, 0xfe, 0xff, 0xff, 0x00, 0x00, 0x0a, 0x00, 0xf5, 0xff,
];

fn drain_visits(stream: &[u8]) -> usize {
    let mut workspace = [0; FRAME.len()];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0xa5; 9];
    let mut offset = 0;
    let mut visits = 0;
    while offset < stream.len() {
        let rest = &stream[offset..];
        let (consumed, result) = parser.feed(rest, &mut output);
        assert!(
            consumed > 0 && result.is_err(),
            "first failing input at {offset}: {rest:02x?} ({result:?})"
        );
        visits += consumed;
        offset += consumed;
        assert_eq!(output, [0xa5; 9], "first failing input at {offset}");
    }
    visits
}

#[test]
fn counts_linear_byte_visits_while_doubling_near_match_headers() {
    let mut small = Vec::new();
    let mut large = Vec::new();
    for _ in 0..16 {
        small.extend_from_slice(&NEAR_MATCHES);
        large.extend_from_slice(&NEAR_MATCHES);
        large.extend_from_slice(&NEAR_MATCHES);
    }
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
