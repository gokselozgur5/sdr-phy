/// CCSDS field generator polynomial x^8 + x^7 + x^2 + x + 1.
pub const GF_FIELD_POLY: u16 = 0x187;

/// Conventional-basis primitive element alpha, polynomial x.
pub const GF_PRIMITIVE: u8 = 0x02;

/// Field addition. Same as bitwise XOR.
pub fn gf_add(a: u8, b: u8) -> u8 {
    a ^ b
}

/// Field multiplication in conventional basis, reduced by GF_FIELD_POLY.
pub fn gf_mul(a: u8, b: u8) -> u8 {
    let mut product = 0u8;
    let mut left = a;
    let mut right = b;
    let reduce = GF_FIELD_POLY as u8;
    for _ in 0..8 {
        if right & 1 != 0 {
            product ^= left;
        }
        let high = left & 0x80;
        left <<= 1;
        if high != 0 {
            left ^= reduce;
        }
        right >>= 1;
    }
    product
}
