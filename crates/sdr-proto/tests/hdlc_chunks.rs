use sdr_dsp::PhyError;
use sdr_proto::HdlcDecoder;

// Recorded stuffed bits for payload [0xFF, 0x03] and independent FCS 0xC21C.
const FRAME_BITS: &[u8] = &[
    0, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0,
    0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 1, 1, 1, 1, 1, 1, 0,
];
const EXPECTED: &[u8] = &[0xFF, 0x03, 0x1C, 0xC2];
// Seven-one abort, then payload [0x42, 0x43] with independent FCS 0x0A0E.
const ABORT_BITS: &[u8] = &[
    1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 1, 0, 0,
    1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 0,
];
const GOOD: &[u8] = &[0x42, 0x43, 0x0E, 0x0A];

fn recover(bits: &[u8]) -> Vec<u8> {
    let mut decoder = HdlcDecoder::new();
    let mut out = [0xa5; 8];
    let mut offset = 0usize;
    while offset < bits.len() {
        let (used, result) = decoder.feed(&bits[offset..], &mut out);
        offset += used;
        if let Ok(Some(len)) = result {
            return out[..len].to_vec();
        }
        assert_eq!(result, Ok(None));
        assert!(used > 0);
    }
    panic!("recorded bits produced no frame");
}

fn recover_split(bits: &[u8], split: usize) -> Vec<u8> {
    let mut decoder = HdlcDecoder::new();
    let mut out = [0xa5; 8];
    let (used, result) = decoder.feed(&bits[..split], &mut out);
    if let Ok(Some(len)) = result {
        return out[..len].to_vec();
    }
    assert_eq!(result, Ok(None));
    assert_eq!(used, split);
    let mut offset = split;
    while offset < bits.len() {
        let (used, result) = decoder.feed(&bits[offset..], &mut out);
        offset += used;
        if let Ok(Some(len)) = result {
            return out[..len].to_vec();
        }
        assert_eq!(result, Ok(None));
        assert!(used > 0);
    }
    panic!("split bits produced no frame");
}

fn drain_until_frame(
    decoder: &mut HdlcDecoder,
    bits: &[u8],
    out: &mut [u8],
    saw_abort: &mut bool,
) -> Option<usize> {
    let mut offset = 0usize;
    while offset < bits.len() {
        let (used, result) = decoder.feed(&bits[offset..], out);
        offset += used;
        match result {
            Ok(Some(len)) => return Some(len),
            Ok(None) => assert!(used > 0),
            Err(PhyError::InvalidParameter("abort")) => *saw_abort = true,
            Err(other) => panic!("unexpected error {other:?}"),
        }
    }
    None
}

#[test]
fn recorded_frame_recovers_independent_bytes() {
    assert_eq!(recover(FRAME_BITS), EXPECTED);
}

#[test]
fn opening_flag_and_ones_run_splits_recover_identical_bytes() {
    for split in 1..8 {
        assert_eq!(recover_split(FRAME_BITS, split), EXPECTED);
    }
    for split in 9..13 {
        assert_eq!(recover_split(FRAME_BITS, split), EXPECTED);
    }
    for split in 15..19 {
        assert_eq!(recover_split(FRAME_BITS, split), EXPECTED);
    }
}

#[test]
fn abort_resync_recovers_identical_bytes() {
    for split in 0..=7 {
        let mut decoder = HdlcDecoder::new();
        let mut out = [0xa5; 8];
        let mut saw_abort = false;
        assert_eq!(
            drain_until_frame(&mut decoder, &ABORT_BITS[..split], &mut out, &mut saw_abort),
            None
        );
        let len = drain_until_frame(&mut decoder, &ABORT_BITS[split..], &mut out, &mut saw_abort)
            .expect("good frame after abort");
        assert!(saw_abort);
        assert_eq!(&out[..len], GOOD);
    }
}
