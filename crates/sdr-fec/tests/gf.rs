use sdr_dsp::PhyError;
use sdr_fec::{gf_add, gf_div, gf_inv, gf_mul, GF_FIELD_POLY, GF_PRIMITIVE};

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

#[test]
fn golden_products_match_independent_reduction() {
    let rows = [
        (0x53, 0xCA, 0xA8),
        (0xFF, 0xFF, 0xE0),
        (0x1D, 0x87, 0x62),
        (0x10, 0x10, 0x87),
        (0x0F, 0xF0, 0x42),
        (0xAA, 0x55, 0x96),
        (0x7B, 0xC4, 0x18),
        (0xE1, 0x1F, 0x1C),
        (0x53, 0x1D, 0xAB),
    ];
    for (a, b, expected) in rows {
        assert_eq!(gf_mul(a, b), expected);
    }
    assert_eq!(gf_mul(0x53, gf_add(0xCA, 0x1D)), 0x03);
    assert_eq!(
        gf_mul(0x53, gf_add(0xCA, 0x1D)),
        gf_add(gf_mul(0x53, 0xCA), gf_mul(0x53, 0x1D))
    );
}

#[test]
fn products_and_inverses_reject_the_dvb_field() {
    assert_eq!(gf_mul(0x80, 0x02), 0x87);
    assert_ne!(gf_mul(0x80, 0x02), 0x1D);
    assert_eq!(gf_mul(0x87, 0x02), 0x89);
    assert_ne!(gf_mul(0x87, 0x02), 0x13);
    assert_eq!(gf_mul(0x53, 0xCA), 0xA8);
    assert_ne!(gf_mul(0x53, 0xCA), 0x8F);
    assert_eq!(gf_mul(0xFF, 0xFF), 0xE0);
    assert_ne!(gf_mul(0xFF, 0xFF), 0xE2);
    assert_eq!(gf_mul(0x1D, 0x87), 0x62);
    assert_ne!(gf_mul(0x1D, 0x87), 0x75);
    assert_eq!(gf_inv(0x02), Ok(0xC3));
    assert_ne!(gf_inv(0x02), Ok(0x8E));
    assert_eq!(gf_inv(0x87), Ok(0x77));
    assert_ne!(gf_inv(0x87), Ok(0xB0));
}

#[test]
fn golden_inverses_and_division() {
    let inverses = [
        (0x01, 0x01),
        (0x02, 0xC3),
        (0x03, 0x82),
        (0x04, 0xA2),
        (0x53, 0x4D),
        (0xCA, 0x6A),
        (0x87, 0x77),
        (0x80, 0xEE),
        (0xFF, 0x4F),
        (0x1D, 0x64),
    ];
    for (a, expected) in inverses {
        assert_eq!(gf_inv(a), Ok(expected));
    }
    let first = [
        0x01, 0xC3, 0x82, 0xA2, 0x7E, 0x41, 0x5A, 0x51, 0x36, 0x3F, 0xAC, 0xE3, 0x68, 0x2D, 0x2A,
        0xEB,
    ];
    for (index, expected) in first.iter().enumerate() {
        assert_eq!(gf_inv((index as u8) + 1), Ok(*expected));
    }
    assert_eq!(gf_div(0x53, 0xCA), Ok(0x7B));
    assert_eq!(gf_div(0xCA, 0x53), Ok(0x49));
    assert_eq!(gf_div(0x01, 0x02), Ok(0xC3));
    assert_eq!(gf_div(0x00, 0x02), Ok(0x00));
    assert_eq!(gf_div(0x87, 0x01), Ok(0x87));
    assert_eq!(gf_div(0xFF, 0xFF), Ok(0x01));
    assert_eq!(gf_div(0xA8, 0xCA), Ok(0x53));
}

#[test]
fn field_polynomial_and_division_by_zero() {
    assert_eq!(GF_FIELD_POLY, 0x187);
    assert_eq!(GF_PRIMITIVE, 0x02);
    assert_eq!(gf_mul(0x80, 0x02), 0x87);
    let zero = Err(PhyError::InvalidParameter("division by zero"));
    assert_eq!(gf_inv(0x00), zero);
    assert_eq!(gf_div(0x00, 0x00), zero);
    assert_eq!(gf_div(0x01, 0x00), zero);
    assert_eq!(gf_div(0x53, 0x00), zero);
    assert_eq!(gf_div(0xFF, 0x00), zero);
}

fn ref_mul(a: u8, b: u8) -> u8 {
    let mut product = 0u8;
    let mut left = a;
    let mut right = b;
    for _ in 0..8 {
        if right & 1 != 0 {
            product ^= left;
        }
        let high = left & 0x80;
        left <<= 1;
        if high != 0 {
            left ^= 0x87;
        }
        right >>= 1;
    }
    product
}

#[test]
fn multiply_matches_reduction_and_every_nonzero_inverse() {
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            assert_eq!(gf_mul(a, b), ref_mul(a, b));
        }
    }
    for a in 1..=255u8 {
        let inverse = gf_inv(a).expect("nonzero field inverse");
        assert_eq!(gf_mul(a, inverse), 1);
    }
}
