use sdr_dsp::PhyError;
use sdr_fec::encode_frame;

#[test]
fn encodes_standard_crc_check_payload() {
    let expected = [
        0x09, 0x00, 0xf6, 0xff, b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', 0x26, 0x39,
        0xf4, 0xcb,
    ];
    let mut output = [0xa5; 19];

    assert_eq!(encode_frame(b"123456789", &mut output), Ok(expected.len()));
    assert_eq!(&output[..expected.len()], &expected);
    assert_eq!(&output[expected.len()..], &[0xa5; 2]);
}

#[test]
fn encodes_empty_payload_into_exact_capacity() {
    let mut output = [0xa5; 8];

    assert_eq!(encode_frame(&[], &mut output), Ok(8));
    assert_eq!(output, [0x00, 0x00, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00]);
}

#[test]
fn short_output_is_untouched_at_every_capacity() {
    let mut output = [0xa5; 10];

    for provided in 0..output.len() {
        assert_eq!(
            encode_frame(b"ab", &mut output[..provided]),
            Err(PhyError::BufferTooSmall {
                required: 10,
                provided,
            }),
        );
        assert_eq!(output, [0xa5; 10]);
    }
}

#[test]
fn encodes_maximum_length_and_preserves_suffix() {
    let payload = vec![0x3c; usize::from(u16::MAX)];
    let payload_end = 4 + payload.len();
    let frame_len = payload_end + 4;
    let mut output = vec![0xa5; frame_len + 2];

    assert_eq!(encode_frame(&payload, &mut output), Ok(frame_len));
    assert_eq!(&output[..4], &[0xff, 0xff, 0x00, 0x00]);
    assert_eq!(&output[4..payload_end], payload.as_slice());
    assert_eq!(&output[frame_len..], &[0xa5; 2]);
}

#[test]
fn oversized_payload_is_rejected_without_writes() {
    let payload = vec![0x3c; usize::from(u16::MAX) + 1];
    let mut output = vec![0xa5; payload.len() + 8];

    assert_eq!(
        encode_frame(&payload, &mut output),
        Err(PhyError::InvalidParameter("payload length"))
    );
    assert!(output.iter().all(|&byte| byte == 0xa5));
}
