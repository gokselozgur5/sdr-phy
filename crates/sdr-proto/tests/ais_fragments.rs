const PAYLOAD_A: &str = "15M67FC000G?ufbE`FepT@3n00Sa";
const PAYLOAD_B: &str = "15M67FC000G?ufbE`FepT@3n00Sb";
const BYTES_A: [u8; 21] = [
    0x20, 0xea, 0x62, 0xb8, 0x26, 0x03, 0x00, 0xa0, 0xf3, 0x6f, 0x57, 0xa9, 0x85, 0xd6, 0x1e, 0x89,
    0x00, 0x6f, 0x00, 0x10, 0x97,
];
const BYTES_B: [u8; 21] = [
    0x20, 0xea, 0x62, 0xb8, 0x26, 0x03, 0x00, 0xa0, 0xf3, 0x6f, 0x57, 0xa9, 0x85, 0xd6, 0x1e, 0x89,
    0x00, 0x6f, 0x00, 0x10, 0x57,
];

fn pack_armor(armor: &str, fill_bits: u8) -> Vec<u8> {
    let mut bits = Vec::new();
    for ch in armor.chars() {
        let mut value = ch as u8 - 48;
        if value > 40 {
            value -= 8;
        }
        for shift in (0..6).rev() {
            bits.push((value >> shift) & 1);
        }
    }
    bits.truncate(bits.len() - usize::from(fill_bits));
    let mut bytes = vec![0u8; bits.len().div_ceil(8)];
    for (i, bit) in bits.iter().enumerate() {
        bytes[i / 8] |= bit << (i % 8);
    }
    bytes
}

#[test]
fn locked_payload_bytes_match_table_c1_pack() {
    assert_eq!(pack_armor(PAYLOAD_A, 0), BYTES_A);
    assert_eq!(pack_armor(PAYLOAD_B, 0), BYTES_B);
}
