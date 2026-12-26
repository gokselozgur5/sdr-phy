use sdr_fec::{encode_rs, rs_correct, RS_K, RS_N, RS_T};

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
