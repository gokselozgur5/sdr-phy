use sdr_dsp::PhyError;
use sdr_fec::{encode_rs, rs_correct, rs_correct_erasures, rs_syndromes, RS_K, RS_N, RS_T};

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

const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

fn xorshift64(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

/// Adds nonzero values at `errors` distinct random positions.
fn damage(mut word: [u8; RS_N], errors: usize, state: &mut u64) -> [u8; RS_N] {
    let mut positions: [usize; RS_N] = core::array::from_fn(|i| i);
    for i in 0..errors {
        let j = i + (xorshift64(state) % (RS_N - i) as u64) as usize;
        positions.swap(i, j);
        word[positions[i]] ^= 1 + (xorshift64(state) % 255) as u8;
    }
    word
}

#[test]
fn random_patterns_up_to_capability_are_restored() {
    let (sent, mut state) = (codeword(), SEED);
    for index in 0..10_000 {
        let errors = index % (RS_T + 1);
        let mut word = damage(sent, errors, &mut state);
        let at = format!("seed {SEED:#x}, word {index}, errors {errors}");
        assert_eq!(rs_correct(&mut word), Ok(errors), "{at}");
        assert_eq!(word, sent, "{at}");
    }
    for index in 10_000..12_000 {
        let errors = RS_T + 1 + index % RS_T;
        let damaged = damage(sent, errors, &mut state);
        let mut word = damaged;
        let at = format!("seed {SEED:#x}, word {index}, errors {errors}");
        match rs_correct(&mut word) {
            Err(PhyError::UncorrectableFrame) => assert_eq!(word, damaged, "{at}"),
            Ok(_) => assert!(rs_syndromes(&word).unwrap().iter().all(|&s| s == 0), "{at}"),
            Err(other) => panic!("{other:?}: {at}"),
        }
    }
}
