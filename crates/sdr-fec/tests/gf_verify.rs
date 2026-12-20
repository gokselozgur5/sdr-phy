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
