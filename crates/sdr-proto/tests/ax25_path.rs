use sdr_proto::{decode_ax25, decode_ax25_with_path};

const ADDRESSES: [(&[u8; 6], u8); 4] = [
    (b"APZ001", 0xe0),
    (b"N0CALL", 0x6e),
    (b"WIDE1 ", 0xe2),
    (b"WIDE2 ", 0x65),
];

fn packet() -> Vec<u8> {
    let mut bytes = Vec::new();
    for (call, flags_and_ssid) in ADDRESSES {
        bytes.extend(call.iter().map(|byte| byte << 1));
        bytes.push(flags_and_ssid);
    }
    bytes.extend([0x03, 0xf0]);
    bytes
}

#[test]
fn preserves_the_recorded_address_path() {
    let bytes = packet();
    let (observation, path) = decode_ax25_with_path(&bytes).unwrap();
    assert_eq!(observation, decode_ax25(&bytes).unwrap());
    let path: Vec<_> = path
        .as_slice()
        .iter()
        .map(|entry| (entry.callsign, entry.ssid(), entry.flags()))
        .collect();
    assert_eq!(
        path,
        [
            (*b"APZ001", 0, 0xe0),
            (*b"N0CALL", 7, 0x60),
            (*b"WIDE1 ", 1, 0xe0),
            (*b"WIDE2 ", 2, 0x61),
        ]
    );
}
