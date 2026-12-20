/// CCSDS field generator polynomial x^8 + x^7 + x^2 + x + 1.
pub const GF_FIELD_POLY: u16 = 0x187;

/// Conventional-basis primitive element alpha, polynomial x.
pub const GF_PRIMITIVE: u8 = 0x02;

/// Field addition. Same as bitwise XOR.
pub fn gf_add(a: u8, b: u8) -> u8 {
    a ^ b
}
