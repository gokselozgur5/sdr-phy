use sdr_fec::{encode_rs, rs_correct, rs_correct_erasures, RS_K, RS_N};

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
