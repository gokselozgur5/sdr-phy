use sdr_fec::{encode_rs, rs_correct, rs_correct_erasures, rs_syndromes, RS_K, RS_N};

fn codeword() -> [u8; RS_N] {
    let info: [u8; RS_K] = core::array::from_fn(|i| (i * 7 + 3) as u8);
    let mut word = [0; RS_N];
    encode_rs(&info, &mut word).unwrap();
    word
}

#[test]
fn restores_thirty_two_erasures_that_plain_correction_cannot() {
    let mut word = [0; RS_N];
    word[..32].fill(0xA5);
    let erasures: Vec<usize> = (0..32).collect();
    assert!(rs_correct(&mut word).is_err());
    assert_eq!(rs_correct_erasures(&mut word, &erasures), Ok(32));
    assert_eq!(word, [0; RS_N]);
}

#[test]
fn restores_twenty_eight_erasures_and_two_errors() {
    let mut word = codeword();
    let erasures: Vec<usize> = (0..28).map(|i| i * 9).collect();
    for &index in &erasures {
        word[index] ^= 0x5A;
    }
    word[1] ^= 0x01;
    word[254] ^= 0xFF;
    assert_eq!(rs_correct_erasures(&mut word, &erasures), Ok(30));
    assert_eq!(word, codeword());
}

fn assert_rejected(mut word: [u8; RS_N], erasures: &[usize]) {
    let before = word;
    assert!(rs_correct_erasures(&mut word, erasures).is_err());
    assert_eq!(word, before);
}

#[test]
fn rejects_bad_erasure_lists_without_writing() {
    let mut word = codeword();
    word[5] ^= 0xA5;
    assert_rejected(word, &[5, 5]);
    assert_rejected(word, &(0..33).collect::<Vec<_>>());
    assert_rejected(word, &[RS_N]);
    assert_rejected(word, &[usize::MAX]);
}

#[test]
fn rejects_a_word_beyond_the_budget_without_writing() {
    let mut word = codeword();
    for byte in &mut word[..31] {
        *byte ^= 0xA5;
    }
    word[200] ^= 0x01;
    assert_rejected(word, &(0..31).collect::<Vec<_>>());
}

#[test]
fn thirty_two_erasures_leave_no_parity_to_detect_an_error() {
    let mut word = codeword();
    word[200] ^= 0x01;
    let erasures: Vec<usize> = (0..32).collect();
    assert_eq!(rs_correct_erasures(&mut word, &erasures), Ok(32));
    assert_ne!(word, codeword());
    assert_eq!(rs_syndromes(&word), Ok([0; 32]));
}

#[test]
fn counts_erased_bytes_that_are_already_right() {
    let mut word = codeword();
    assert_eq!(rs_correct_erasures(&mut word, &[0, 254]), Ok(2));
    assert_eq!(word, codeword());
}

#[test]
fn thirty_erasures_can_still_give_a_wrong_codeword() {
    let erasures: Vec<usize> = (0..30).collect();
    let mut wrong = 0;
    for second in 101..255 {
        let mut word = codeword();
        word[100] ^= 0x01;
        word[second] ^= 0x02;
        let before = word;
        match rs_correct_erasures(&mut word, &erasures) {
            Ok(count) => {
                if count == 31 && word != codeword() {
                    assert_eq!(rs_syndromes(&word), Ok([0; 32]));
                    wrong += 1;
                }
            }
            Err(_) => assert_eq!(word, before),
        }
    }
    assert!(wrong > 0);
}
