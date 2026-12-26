use sdr_fec::{encode_rs, rs_syndromes, RS_K, RS_N};

fn codeword() -> [u8; RS_N] {
    let info: [u8; RS_K] = core::array::from_fn(|i| i as u8);
    let mut word = [0; RS_N];
    encode_rs(&info, &mut word).unwrap();
    word
}

fn corrupted(errors: &[(usize, u8)]) -> [u8; RS_N] {
    let mut word = codeword();
    for &(index, value) in errors {
        word[index] ^= value;
    }
    word
}

#[test]
fn syndromes_use_the_ccsds_root_sequence() {
    assert_eq!(rs_syndromes(&codeword()), Ok([0; 32]));
    let word = corrupted(&[(0, 0x01), (200, 0x80)]);
    let syndromes = rs_syndromes(&word).unwrap();
    assert_eq!(syndromes[..4], [0x81, 0xCB, 0x72, 0xB6]);
}
