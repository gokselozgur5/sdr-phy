use sdr_fec::Whitener;

#[test]
fn known_trace_and_round_trip() {
    // Seed 1 gives y[0..8] = 1,0,0,0,0,0,0,0.
    // Extend with y[n+8] = y[n+6] ^ y[n+5] ^ y[n+4] ^ y[n].
    let mask = [0x01, 0x8d, 0x17, 0xfe];
    let source = [0x21, 0x43, 0x65, 0x87];
    let mut whitened = [0; 4];
    let mut recovered = [0; 4];

    assert_eq!(
        Whitener::new(1).unwrap().apply(&source, &mut whitened, 32),
        Ok(32)
    );
    assert_eq!(whitened, core::array::from_fn(|i| source[i] ^ mask[i]));
    assert_eq!(
        Whitener::new(1)
            .unwrap()
            .apply(&whitened, &mut recovered, 32),
        Ok(32)
    );
    assert_eq!(recovered, source);
}
