const CRC24_POLY: u32 = 0x00ff_f409;

/// Returns the 24-bit Mode S CRC remainder of `bytes`.
pub fn crc24(bytes: &[u8]) -> u32 {
    let mut crc = 0u32;
    for &byte in bytes {
        crc ^= u32::from(byte) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if crc & 0x0100_0000 != 0 {
                crc ^= CRC24_POLY | 0x0100_0000;
            }
        }
    }
    crc & 0x00ff_ffff
}
