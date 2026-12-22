use sdr_dsp::PhyError;
use sdr_proto::{crc16_hdlc, decode_ax25, decode_ax25_with_path, Ax25Decoder};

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

fn recording(bytes: &[u8]) -> Vec<u8> {
    let flag = [0, 1, 1, 1, 1, 1, 1, 0];
    let mut bits = flag.to_vec();
    let mut ones = 0;
    for byte in bytes.iter().copied().chain(crc16_hdlc(bytes).to_le_bytes()) {
        for shift in 0..8 {
            let bit = (byte >> shift) & 1;
            bits.push(bit);
            ones = if bit == 1 { ones + 1 } else { 0 };
            if ones == 5 {
                bits.push(0);
                ones = 0;
            }
        }
    }
    bits.extend(flag);
    bits
}

#[test]
fn malformed_paths_leave_the_preceding_record_intact() {
    let bytes = packet();
    let (expected, path) = decode_ax25_with_path(&bytes).unwrap();
    let mut decoder = Ax25Decoder::new();
    let mut out = [expected];
    out[0].control = 0;
    let good = recording(&bytes);
    assert_eq!(decoder.feed(&good, &mut out), (good.len(), Ok(Some(1))));
    assert_eq!(out[0], expected);
    assert_eq!(decoder.address_path(), path.as_slice());

    let mut missing_terminal = bytes[..28].to_vec();
    missing_terminal[27] &= !1;
    for malformed in [&missing_terminal[..], &bytes[..27]] {
        let bits = recording(malformed);
        assert_eq!(
            decoder.feed(&bits, &mut out),
            (bits.len(), Err(PhyError::InvalidParameter("address")))
        );
        assert_eq!(out[0], expected);
        assert_eq!(decoder.address_path(), path.as_slice());
    }
}

#[test]
fn full_path_is_published_only_when_output_accepts_it() {
    let mut bytes = packet();
    let relay = bytes[14..21].to_vec();
    bytes.truncate(21);
    for _ in 0..6 {
        bytes.extend_from_slice(&relay);
    }
    bytes.extend(packet()[21..].iter().copied());
    let (expected, path) = decode_ax25_with_path(&bytes).unwrap();
    assert_eq!(path.as_slice().len(), 10);
    assert_eq!(path.as_slice()[9].ssid_octet, 0x65);

    let bits = recording(&bytes);
    let mut decoder = Ax25Decoder::new();
    assert_eq!(
        decoder.feed(&bits, &mut []),
        (
            bits.len(),
            Err(PhyError::BufferTooSmall {
                required: 1,
                provided: 0,
            }),
        )
    );
    assert!(decoder.address_path().is_empty());
    let mut out = [decode_ax25(&packet()).unwrap()];
    assert_eq!(decoder.feed(&[], &mut out), (0, Ok(Some(1))));
    assert_eq!(out[0], expected);
    assert_eq!(decoder.address_path(), path.as_slice());

    bytes[69] &= !1;
    assert_eq!(
        decode_ax25_with_path(&bytes),
        Err(PhyError::InvalidParameter("address count"))
    );
}
