use sdr_fec::{
    GF_FIELD_POLY, GF_PRIMITIVE, RS_2T, RS_CODE_GENERATOR, RS_FCR, RS_K, RS_N, RS_PRIM, RS_T,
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
