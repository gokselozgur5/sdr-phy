use sdr_fec::{gf_add, gf_mul, GF_FIELD_POLY, GF_PRIMITIVE};

#[test]
fn field_constants_addition_and_multiply_identities() {
    assert_eq!(GF_FIELD_POLY, 0x187);
    assert_eq!(GF_PRIMITIVE, 0x02);
    assert_eq!(gf_add(0x53, 0xCA), 0x99);
    assert_eq!(gf_add(0xA5, 0xA5), 0x00);
    assert_eq!(gf_mul(0x00, 0x53), 0x00);
    assert_eq!(gf_mul(0x01, 0xA5), 0xA5);
    assert_eq!(gf_mul(0x02, 0x02), 0x04);
    assert_eq!(gf_mul(0x80, 0x02), 0x87);
    assert_eq!(gf_mul(0x87, 0x02), 0x89);
}
