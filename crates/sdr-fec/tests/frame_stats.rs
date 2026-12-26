use sdr_dsp::PhyError;
use sdr_fec::{encode_frame, FrameParser};

fn frame() -> [u8; 9] {
    let mut frame = [0; 9];
    encode_frame(&[0xaa], &mut frame).unwrap();
    frame
}

fn counts(parser: &FrameParser<'_>) -> (u64, u64) {
    (parser.header_rejections(), parser.checksum_rejections())
}

#[test]
fn split_delivery_and_short_output_are_not_rejections() {
    let mut workspace = [0; 9];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0];

    for (index, byte) in frame().iter().enumerate() {
        let expected = (index == 8).then_some(1);
        assert_eq!(parser.feed(&[*byte], &mut output), (1, Ok(expected)));
        assert_eq!(counts(&parser), (0, 0));
    }

    let short = parser.feed(&frame(), &mut []).1;
    assert!(matches!(short, Err(PhyError::BufferTooSmall { .. })));
    assert_eq!(counts(&parser), (0, 0));
    assert_eq!(parser.feed(&[], &mut output), (0, Ok(Some(1))));
    assert_eq!(counts(&parser), (0, 0));
}

#[test]
fn counts_each_rejected_frame_once_by_cause() {
    let mut workspace = [0; 9];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0];
    let mut corrupt = frame();
    corrupt[8] ^= 0x01;

    assert!(parser.feed(&corrupt, &mut output).1.is_err());
    assert_eq!(counts(&parser), (0, 1));
    assert_eq!(parser.feed(&[], &mut output), (0, Ok(None)));
    assert_eq!(counts(&parser), (0, 1));

    // Wrong complement, then a length that exceeds the workspace.
    assert!(parser.feed(&[1, 0, 0, 0], &mut output).1.is_err());
    assert_eq!(counts(&parser), (1, 1));
    assert!(parser.feed(&[2, 0, 0xfd, 0xff], &mut output).1.is_err());
    assert_eq!(counts(&parser), (2, 1));
}

#[test]
fn reset_and_later_valid_frames_keep_the_counts() {
    let mut workspace = [0; 9];
    let mut parser = FrameParser::new(&mut workspace).unwrap();
    let mut output = [0];

    assert!(parser.feed(&[1, 0, 0, 0], &mut output).1.is_err());
    assert_eq!(parser.feed(&frame()[..5], &mut output), (5, Ok(None)));
    parser.reset();
    assert_eq!(counts(&parser), (1, 0));
    assert_eq!(parser.feed(&frame(), &mut output), (9, Ok(Some(1))));
    assert_eq!(counts(&parser), (1, 0));
}
