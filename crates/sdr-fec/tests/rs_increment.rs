use sdr_fec::{encode_rs, RsParityEncoder, RS_CODE_GENERATOR};

const GOLDEN_PARITY: [u8; 32] = [
    0x2F, 0xBD, 0x4F, 0xB4, 0x74, 0x84, 0x94, 0xB9, 0xAC, 0xD5, 0x54, 0x62, 0x72, 0x12, 0xEE, 0xB3,
    0xEB, 0xED, 0x41, 0x19, 0x1D, 0xE1, 0xD3, 0x63, 0x20, 0xEA, 0x49, 0x29, 0x0B, 0x25, 0xAB, 0xCF,
];

fn counting_info() -> [u8; 223] {
    core::array::from_fn(|i| i as u8)
}

fn feed_uneven(enc: &mut RsParityEncoder, info: &[u8; 223]) {
    let mut offset = 0;
    for len in [1usize, 7, 40, 3, 100, 72] {
        assert_eq!(enc.update(&info[offset..offset + len]), Ok(len));
        offset += len;
    }
}

#[test]
fn uneven_groups_match_complete_codeword() {
    let info = counting_info();
    let mut enc = RsParityEncoder::new();
    feed_uneven(&mut enc, &info);
    let mut output = [0xA5; 34];
    assert_eq!(enc.finalize(&mut output), Ok(32));
    assert_eq!(&output[..32], &GOLDEN_PARITY);
    assert_eq!(&output[32..], &[0xA5; 2]);
    let mut codeword = [0u8; 255];
    assert_eq!(encode_rs(&info, &mut codeword), Ok(255));
    assert_eq!(&codeword[..223], &info);
    assert_eq!(&codeword[223..], &GOLDEN_PARITY);
    let mut again = [0u8; 32];
    assert_eq!(enc.finalize(&mut again), Ok(32));
    assert_eq!(again, GOLDEN_PARITY);
}

#[test]
fn last_byte_impulse_locks_high_degree_first_parity() {
    let mut last = [0u8; 223];
    last[222] = 1;
    let mut enc = RsParityEncoder::default();
    assert_eq!(enc.update(&last), Ok(223));
    let mut parity = [0u8; 32];
    assert_eq!(enc.finalize(&mut parity), Ok(32));
    let mut expected = [0u8; 32];
    expected.copy_from_slice(&RS_CODE_GENERATOR[..32]);
    expected.reverse();
    assert_eq!(parity, expected);
}

const LENGTH_ERR: Result<usize, sdr_dsp::PhyError> =
    Err(sdr_dsp::PhyError::InvalidParameter("information length"));

fn filled(n: usize) -> RsParityEncoder {
    let mut enc = RsParityEncoder::new();
    assert_eq!(enc.update(&vec![0u8; n]), Ok(n));
    enc
}

#[test]
fn refuses_early_finalize_overflow_and_short_buffer() {
    let mut sentinel = [0x5A; 32];
    assert_eq!(RsParityEncoder::new().finalize(&mut sentinel), LENGTH_ERR);
    assert_eq!(filled(1).finalize(&mut sentinel), LENGTH_ERR);
    assert_eq!(filled(222).finalize(&mut sentinel), LENGTH_ERR);
    assert_eq!(sentinel, [0x5A; 32]);
    let mut fresh = RsParityEncoder::new();
    assert_eq!(fresh.update(&[0u8; 224]), LENGTH_ERR);
    let mut done = filled(223);
    assert_eq!(done.update(&[1]), LENGTH_ERR);
    let mut empty = [];
    assert_eq!(
        done.finalize(&mut empty),
        Err(sdr_dsp::PhyError::BufferTooSmall {
            required: 32,
            provided: 0
        })
    );
    let mut short = [0x5A; 31];
    assert_eq!(
        done.finalize(&mut short),
        Err(sdr_dsp::PhyError::BufferTooSmall {
            required: 32,
            provided: 31
        })
    );
    assert_eq!(short, [0x5A; 31]);
    let mut early_empty = [];
    assert_eq!(filled(222).finalize(&mut early_empty), LENGTH_ERR);
    let info = counting_info();
    let mut stream = RsParityEncoder::new();
    feed_uneven(&mut stream, &info);
    let mut tiny = [0x5A; 31];
    assert!(stream.finalize(&mut tiny).is_err());
    assert_eq!(tiny, [0x5A; 31]);
    let mut retry = [0u8; 32];
    assert_eq!(stream.finalize(&mut retry), Ok(32));
    assert_eq!(retry, GOLDEN_PARITY);
}

#[test]
fn reset_starts_a_new_block_and_rejects_prim_one_parity() {
    let info = counting_info();
    let mut enc = RsParityEncoder::new();
    assert_eq!(enc.update(&[]), Ok(0));
    assert_eq!(enc.update(&info[..10]), Ok(10));
    assert_eq!(enc.update(&[]), Ok(0));
    enc.reset();
    assert_eq!(enc.finalize(&mut [0u8; 32]), LENGTH_ERR);
    assert_eq!(enc.update(&[0xA5; 223]), Ok(223));
    assert_eq!(enc.update(&[]), Ok(0));
    let mut parity = [0u8; 32];
    assert_eq!(enc.finalize(&mut parity), Ok(32));
    assert_eq!(parity, [0xA5; 32]);
    enc.reset();
    feed_uneven(&mut enc, &info);
    assert_eq!(enc.finalize(&mut parity), Ok(32));
    assert_eq!(parity, GOLDEN_PARITY);
    enc.reset();
    feed_uneven(&mut enc, &info);
    assert_eq!(enc.finalize(&mut parity), Ok(32));
    assert_eq!(parity, GOLDEN_PARITY);
    let mut zeros = RsParityEncoder::new();
    assert_eq!(zeros.update(&[0; 223]), Ok(223));
    assert_eq!(zeros.finalize(&mut parity), Ok(32));
    assert_eq!(parity, [0; 32]);
    let mut first = [0u8; 223];
    first[0] = 1;
    let mut head = RsParityEncoder::new();
    assert_eq!(head.update(&first), Ok(223));
    assert_eq!(head.finalize(&mut parity), Ok(32));
    assert_eq!(&parity, &RS_CODE_GENERATOR[..32]);
    let mut mid = RsParityEncoder::new();
    assert_eq!(mid.update(&[0u8; 200]), Ok(200));
    assert_eq!(mid.update(&[0u8; 24]), LENGTH_ERR);
    assert_eq!(mid.update(&[0u8; 23]), Ok(23));
    assert_ne!(
        &GOLDEN_PARITY[..8],
        &[0x9E, 0xE7, 0x4A, 0x9B, 0x27, 0xF4, 0x3A, 0xCE]
    );
}
