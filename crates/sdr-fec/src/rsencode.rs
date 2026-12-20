/// Reed-Solomon codeword length in bytes.
pub const RS_N: usize = 255;

/// Reed-Solomon information length in bytes.
pub const RS_K: usize = 223;

/// Reed-Solomon parity length in bytes. Equals 2E for E = 16.
pub const RS_2T: usize = 32;

/// Reed-Solomon error-correction capability in bytes.
pub const RS_T: usize = 16;

/// CCSDS first consecutive root index. Roots are alpha^(RS_PRIM * (RS_FCR + i)).
pub const RS_FCR: u8 = 112;

/// CCSDS root stepper. Equals 11, so the roots are powers of alpha^11.
pub const RS_PRIM: u8 = 11;

/// CCSDS E=16 generator coefficients G_0 through G_32, low degree first.
pub const RS_CODE_GENERATOR: [u8; 33] = [
    0x01, 0x5B, 0x7F, 0x56, 0x10, 0x1E, 0x0D, 0xEB, 0x61, 0xA5, 0x08, 0x2A, 0x36, 0x56, 0xAB, 0x20,
    0x71, 0x20, 0xAB, 0x56, 0x36, 0x2A, 0x08, 0xA5, 0x61, 0xEB, 0x0D, 0x1E, 0x10, 0x56, 0x7F, 0x5B,
    0x01,
];
