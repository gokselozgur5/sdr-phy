use sdr_dsp::PhyError;
use sdr_fec::{encode_rs, rs_correct, rs_correct_erasures, RS_K, RS_N, RS_T};

fn codeword() -> [u8; RS_N] {
    let info: [u8; RS_K] = core::array::from_fn(|i| (i * 7 + 3) as u8);
    let mut word = [0; RS_N];
    encode_rs(&info, &mut word).unwrap();
    word
}

/// Corrupts `count` positions, 15 bytes apart, with distinct nonzero values.
fn corrupted(count: usize) -> [u8; RS_N] {
    let mut word = codeword();
    for i in 0..count {
        word[i * 15] ^= i as u8 + 1;
    }
    word
}

#[test]
fn restores_two_errors_at_both_ends() {
    let mut word = codeword();
    word[0] ^= 0x01;
    word[254] ^= 0xA5;
    assert_eq!(rs_correct(&mut word), Ok(2));
    assert_eq!(word, codeword());
}

#[test]
fn restores_the_full_correction_capability() {
    let mut word = corrupted(RS_T);
    assert_eq!(rs_correct(&mut word), Ok(RS_T));
    assert_eq!(word, codeword());
}

#[test]
fn preserves_the_input_beyond_capability() {
    let mut word = corrupted(RS_T + 1);
    assert!(rs_correct(&mut word).is_err());
    assert_eq!(word, corrupted(RS_T + 1));
}

#[test]
fn reports_zero_for_a_clean_codeword() {
    let mut word = codeword();
    assert_eq!(rs_correct(&mut word), Ok(0));
    assert_eq!(word, codeword());
}

#[test]
fn rejects_a_wrong_length() {
    let mut word = [0; RS_N - 1];
    assert!(rs_correct(&mut word).is_err());
}

#[test]
fn beyond_capability_is_uncorrectable() {
    let uncorrectable = Err(PhyError::UncorrectableFrame);
    let mut heavy = codeword();
    (0..81).for_each(|i| heavy[2 * i] ^= i as u8 + 1);
    for damaged in [corrupted(RS_T + 1), heavy] {
        let mut word = damaged;
        assert_eq!(rs_correct(&mut word), uncorrectable);
        assert_eq!(word, damaged);
    }
    let mut damaged = codeword();
    (0..31).for_each(|i| damaged[i] ^= 0xA5);
    damaged[200] ^= 0x01;
    let erasures: [usize; 33] = core::array::from_fn(|i| i);
    let mut word = damaged;
    assert_eq!(
        rs_correct_erasures(&mut word, &erasures[..31]),
        uncorrectable
    );
    assert_eq!(word, damaged);
    let invalid = |what| Err(PhyError::InvalidParameter(what));
    let short = rs_correct(&mut word[1..]);
    assert_eq!(short, invalid("codeword length"));
    let repeated = rs_correct_erasures(&mut word, &[5, 5]);
    assert_eq!(repeated, invalid("erasure index"));
    let too_many = rs_correct_erasures(&mut word, &erasures);
    assert_eq!(too_many, invalid("erasure count"));
}
