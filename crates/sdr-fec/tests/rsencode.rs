use sdr_dsp::PhyError;
use sdr_fec::{
    encode_rs, gf_mul, GF_FIELD_POLY, GF_PRIMITIVE, RS_2T, RS_CODE_GENERATOR, RS_FCR, RS_K, RS_N,
    RS_PRIM, RS_T,
};

const GENERATOR: [u8; 33] = [
    0x01, 0x5B, 0x7F, 0x56, 0x10, 0x1E, 0x0D, 0xEB, 0x61, 0xA5, 0x08, 0x2A, 0x36, 0x56, 0xAB, 0x20,
    0x71, 0x20, 0xAB, 0x56, 0x36, 0x2A, 0x08, 0xA5, 0x61, 0xEB, 0x0D, 0x1E, 0x10, 0x56, 0x7F, 0x5B,
    0x01,
];

#[test]
fn reed_solomon_constants_match_ccsds_e16() {
    assert_eq!(RS_N, 255);
    assert_eq!(RS_K, 223);
    assert_eq!(RS_2T, 32);
    assert_eq!(RS_T, 16);
    assert_eq!(RS_FCR, 112);
    assert_eq!(RS_PRIM, 11);
    assert_eq!(RS_CODE_GENERATOR, GENERATOR);
    assert_eq!(RS_CODE_GENERATOR[0], 0x01);
    assert_eq!(RS_CODE_GENERATOR[32], 0x01);
    for i in 0..33 {
        assert_eq!(RS_CODE_GENERATOR[i], RS_CODE_GENERATOR[32 - i]);
    }
    assert_eq!(RS_CODE_GENERATOR[3], 0x56);
    assert_eq!(RS_CODE_GENERATOR[13], 0x56);
    assert_eq!(RS_CODE_GENERATOR[19], 0x56);
    assert_eq!(RS_CODE_GENERATOR[29], 0x56);
    assert_eq!(GF_FIELD_POLY, 0x187);
    assert_eq!(GF_PRIMITIVE, 0x02);
    let rejected = [0x01, 0x45, 0xFB, 0xEF, 0x26, 0x69, 0x14, 0xEE];
    assert_ne!(&RS_CODE_GENERATOR[..8], &rejected);
    let mut high_degree_first = RS_CODE_GENERATOR;
    high_degree_first.reverse();
    assert_ne!(&high_degree_first[..8], &rejected);
}

const GOLDEN_PARITY: [u8; 32] = [
    0x2F, 0xBD, 0x4F, 0xB4, 0x74, 0x84, 0x94, 0xB9, 0xAC, 0xD5, 0x54, 0x62, 0x72, 0x12, 0xEE, 0xB3,
    0xEB, 0xED, 0x41, 0x19, 0x1D, 0xE1, 0xD3, 0x63, 0x20, 0xEA, 0x49, 0x29, 0x0B, 0x25, 0xAB, 0xCF,
];

fn counting_info() -> [u8; 223] {
    let mut info = [0u8; 223];
    for (i, byte) in info.iter_mut().enumerate() {
        *byte = i as u8;
    }
    info
}

#[test]
fn preserves_information_and_matches_golden_parity() {
    let info = counting_info();
    let mut output = [0xA5; 257];
    assert_eq!(encode_rs(&info, &mut output), Ok(255));
    assert_eq!(&output[..223], &info);
    assert_eq!(&output[223..255], &GOLDEN_PARITY);
    assert_eq!(&output[255..], &[0xA5; 2]);
    assert_eq!(
        &GOLDEN_PARITY[..8],
        &[0x2F, 0xBD, 0x4F, 0xB4, 0x74, 0x84, 0x94, 0xB9]
    );
    assert_ne!(
        &output[223..231],
        &[0x9E, 0xE7, 0x4A, 0x9B, 0x27, 0xF4, 0x3A, 0xCE]
    );
}

fn parity_of(info: &[u8; 223]) -> [u8; 32] {
    let mut output = [0u8; 255];
    assert_eq!(encode_rs(info, &mut output), Ok(255));
    assert_eq!(&output[..223], info);
    output[223..].try_into().unwrap()
}

#[test]
fn secondary_fixtures_lock_degree_order_and_constant_bytes() {
    assert_eq!(parity_of(&[0; 223]), [0; 32]);
    assert_eq!(parity_of(&[0xA5; 223]), [0xA5; 32]);

    let mut last = [0u8; 223];
    last[222] = 1;
    let mut g31_to_g0 = [0u8; 32];
    g31_to_g0.copy_from_slice(&GENERATOR[..32]);
    g31_to_g0.reverse();
    assert_eq!(parity_of(&last), g31_to_g0);

    let mut first = [0u8; 223];
    first[0] = 1;
    assert_eq!(&parity_of(&first), &GENERATOR[..32]);
}

#[test]
fn rejects_inconsistent_lengths_and_retries_after_short_output() {
    let info = counting_info();
    let length_err = Err(PhyError::InvalidParameter("information length"));
    for len in [0usize, 1, 222, 224, 255] {
        let mut output = [0x5A; 255];
        assert_eq!(encode_rs(&vec![0u8; len], &mut output), length_err);
        assert_eq!(output, [0x5A; 255]);
    }

    let mut empty = [];
    assert_eq!(
        encode_rs(&info, &mut empty),
        Err(PhyError::BufferTooSmall {
            required: 255,
            provided: 0,
        })
    );
    let mut short = [0x5A; 254];
    assert_eq!(
        encode_rs(&info, &mut short),
        Err(PhyError::BufferTooSmall {
            required: 255,
            provided: 254,
        })
    );
    assert_eq!(short, [0x5A; 254]);

    let mut both_bad = [];
    assert_eq!(encode_rs(&[0u8; 222], &mut both_bad), length_err);

    let mut retry = [0xA5; 255];
    assert_eq!(encode_rs(&info, &mut retry), Ok(255));
    assert_eq!(&retry[..223], &info);
    assert_eq!(&retry[223..], &GOLDEN_PARITY);
}

fn alpha_pow(exp: u16) -> u8 {
    let mut value = 1u8;
    for _ in 0..exp {
        value = gf_mul(value, 0x02);
    }
    value
}

fn locked_root(i: u16) -> u8 {
    alpha_pow((11 * (112 + i)) % 255)
}

fn syndrome_bytes(codeword: &[u8]) -> [u8; 32] {
    let mut syndromes = [0u8; 32];
    for (i, slot) in syndromes.iter_mut().enumerate() {
        let root = locked_root(i as u16);
        let mut acc = 0u8;
        for &byte in codeword {
            acc = gf_mul(acc, root) ^ byte;
        }
        *slot = acc;
    }
    syndromes
}

#[test]
fn evaluates_all_syndromes_on_encoded_output() {
    let info = counting_info();
    let mut output = [0u8; 255];
    assert_eq!(encode_rs(&info, &mut output), Ok(255));
    assert_eq!(syndrome_bytes(&output), [0; 32]);

    output[0] ^= 1;
    assert_ne!(syndrome_bytes(&output), [0; 32]);
    assert_eq!(encode_rs(&info, &mut output), Ok(255));
    output[254] ^= 0x80;
    assert_ne!(syndrome_bytes(&output), [0; 32]);
}

#[test]
fn secondary_fixtures_have_zero_syndromes() {
    let mut last = [0u8; 223];
    last[222] = 1;
    let mut first = [0u8; 223];
    first[0] = 1;
    for info in [[0; 223], [0xA5; 223], last, first] {
        let mut output = [0u8; 255];
        assert_eq!(encode_rs(&info, &mut output), Ok(255));
        assert_eq!(syndrome_bytes(&output), [0; 32]);
    }
}
