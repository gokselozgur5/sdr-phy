use sdr_fec::Whitener;

#[test]
fn resumes_at_a_bit_offset() {
    let mut whitener = Whitener::new(1).unwrap();
    whitener.advance(5);
    let mut output = [0];

    assert_eq!(whitener.apply(&[0], &mut output, 8), Ok(8));
    assert_eq!(output, [0x68]);
}

#[test]
fn zero_distance_keeps_the_position() {
    let mut whitener = Whitener::new(1).unwrap();
    whitener.advance(0);
    let mut output = [0; 2];

    assert_eq!(whitener.apply(&[0; 2], &mut output, 16), Ok(16));
    assert_eq!(output, [0x01, 0x8d]);
}

fn next_bytes(whitener: &mut Whitener) -> [u8; 4] {
    let mut output = [0; 4];
    assert_eq!(whitener.apply(&[0; 4], &mut output, 32), Ok(32));
    output
}

#[test]
fn matches_sequential_bits_over_several_periods() {
    for seed in [1, 0xa5, 0xff] {
        let mut trace = [0; 133];
        let mut reference = Whitener::new(seed).unwrap();
        assert_eq!(reference.apply(&[0; 133], &mut trace, 1064), Ok(1064));
        for offset in 0..=1024 {
            let mut skipped = Whitener::new(seed).unwrap();
            skipped.advance(offset as u64);
            let expected: [u8; 4] = core::array::from_fn(|byte| {
                (0..8).fold(0, |value, bit| {
                    let at = offset + byte * 8 + bit;
                    value | (((trace[at / 8] >> (at % 8)) & 1) << bit)
                })
            });
            assert_eq!(next_bytes(&mut skipped), expected, "offset {offset}");
        }
    }
}

#[test]
fn very_large_offsets_reduce_by_the_period() {
    // 2^64 - 1 is a multiple of 255, so u64::MAX lands on the start.
    for (offset, equivalent) in [(u64::MAX, 0), (u64::MAX - 1, 254), (1 << 63, 128)] {
        let mut skipped = Whitener::new(1).unwrap();
        skipped.advance(offset);
        let mut sequential = Whitener::new(1).unwrap();
        for _ in 0..equivalent {
            assert_eq!(sequential.apply(&[0], &mut [0], 1), Ok(1));
        }
        assert_eq!(next_bytes(&mut skipped), next_bytes(&mut sequential));
    }
}
