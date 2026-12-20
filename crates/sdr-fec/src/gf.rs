use sdr_dsp::PhyError;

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

/// Multiplicative inverse. Zero has no inverse.
pub fn gf_inv(a: u8) -> Result<u8, PhyError> {
    if a == 0 {
        return Err(PhyError::InvalidParameter("division by zero"));
    }
    let mut result = 1u8;
    let mut base = a;
    let mut exp = 254u8;
    while exp != 0 {
        if exp & 1 != 0 {
            result = gf_mul(result, base);
        }
        base = gf_mul(base, base);
        exp >>= 1;
    }
    Ok(result)
}

/// Field division a / b. A zero divisor is an error.
pub fn gf_div(a: u8, b: u8) -> Result<u8, PhyError> {
    Ok(gf_mul(a, gf_inv(b)?))
}
