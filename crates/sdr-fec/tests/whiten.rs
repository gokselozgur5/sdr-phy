use sdr_dsp::PhyError;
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

#[test]
fn continues_across_partial_bytes_and_reverses() {
    let mut whitener = Whitener::new(1).unwrap();
    let mut first = [0; 1];
    let mut second = [0; 2];
    assert_eq!(whitener.apply(&[0xb5], &mut first, 5), Ok(5));
    assert_eq!(first, [0xb4]);
    assert_eq!(whitener.apply(&[0xa3, 0x5f], &mut second, 11), Ok(11));
    assert_eq!(second, [0xcb, 0x5b]);

    let mut dewhitener = Whitener::new(1).unwrap();
    let mut first_source = [0; 1];
    let mut second_source = [0; 2];
    assert_eq!(dewhitener.apply(&first, &mut first_source, 5), Ok(5));
    assert_eq!(dewhitener.apply(&second, &mut second_source, 11), Ok(11));
    assert_eq!(first_source, [0xb5]);
    assert_eq!(second_source, [0xa3, 0x5f]);
}

#[test]
fn rejects_zero_seed() {
    assert!(matches!(
        Whitener::new(0),
        Err(PhyError::InvalidParameter("seed"))
    ));
}

#[test]
fn preserves_output_and_state_after_invalid_lengths() {
    let mut whitener = Whitener::new(1).unwrap();
    let mut output = [0xaa; 2];
    assert_eq!(
        whitener.apply(&[0; 2], &mut output[..1], 9),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(
        whitener.apply(&[0], &mut output, 9),
        Err(PhyError::InvalidParameter("bit_len"))
    );
    assert_eq!(output, [0xaa; 2]);
    assert_eq!(whitener.apply(&[0; 2], &mut output, 16), Ok(16));
    assert_eq!(output, [0x01, 0x8d]);
}

#[test]
fn known_trace_with_mixed_seed_bits() {
    let mut output = [0; 2];
    let mut whitener = Whitener::new(0xa5).unwrap();

    assert_eq!(whitener.apply(&[0; 2], &mut output, 16), Ok(16));
    assert_eq!(output, [0xa5, 0x48]);
}
