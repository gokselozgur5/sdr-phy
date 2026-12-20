use sdr_fec::{gf_mul, GF_FIELD_POLY};

fn carryless_mul(a: u8, b: u8) -> u16 {
    let mut product = 0u16;
    for bit in 0..8 {
        if (b >> bit) & 1 != 0 {
            product ^= (a as u16) << bit;
        }
    }
    product
}

fn reduce_poly(mut product: u16) -> u8 {
    for bit in (8..16).rev() {
        if product & (1 << bit) != 0 {
            product ^= GF_FIELD_POLY << (bit - 8);
        }
    }
    product as u8
}

fn independent_mul(a: u8, b: u8) -> u8 {
    reduce_poly(carryless_mul(a, b))
}

#[test]
fn every_product_matches_independent_reduction() {
    assert_eq!(GF_FIELD_POLY, 0x187);
    let mut smallest = None;
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            let got = gf_mul(a, b);
            let expected = independent_mul(a, b);
            if got != expected && smallest.is_none() {
                smallest = Some((a, b, got, expected));
            }
        }
    }
    if let Some((a, b, got, expected)) = smallest {
        panic!(
            "mismatch at smallest input ({a:#04x}, {b:#04x}): got {got:#04x}, expected {expected:#04x}"
        );
    }
}

const LOG_ZERO: u8 = 255;

#[test]
fn nonzero_cycle_keeps_zero_log_as_sentinel() {
    assert_eq!(sdr_fec::GF_PRIMITIVE, 0x02);
    let mut log = [LOG_ZERO; 256];
    let mut value = 1u8;
    let mut smallest = None;
    for exp in 0..255u8 {
        if value == 0 || log[value as usize] != LOG_ZERO {
            if smallest.is_none() {
                smallest = Some(value);
            }
        } else {
            log[value as usize] = exp;
        }
        let next = gf_mul(value, sdr_fec::GF_PRIMITIVE);
        if next != independent_mul(value, sdr_fec::GF_PRIMITIVE) && smallest.is_none() {
            smallest = Some(value);
        }
        value = next;
    }
    assert_eq!(value, 1);
    assert_eq!(log[0], LOG_ZERO);
    assert_eq!(log[1], 0);
    assert_ne!(log[0], log[1]);
    for a in 1..=255u8 {
        assert_ne!(log[a as usize], LOG_ZERO);
    }
    if let Some(input) = smallest {
        panic!("cycle mismatch at smallest input {input:#04x}");
    }
}
