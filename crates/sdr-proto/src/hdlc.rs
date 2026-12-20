/// CRC-16/X.25 frame-check value used by HDLC, AX.25 and AIS.
pub fn crc16_hdlc(bytes: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for &byte in bytes {
        crc ^= u16::from(byte);
        for _ in 0..8 {
            let mask = 0u16.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0x8408 & mask);
        }
    }
    !crc
}
