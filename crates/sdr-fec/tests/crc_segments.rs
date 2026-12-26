use sdr_dsp::PhyError;
use sdr_fec::{encode_frame, PayloadCrc};

#[test]
fn every_partition_matches_contiguous_crc() {
    let payload = b"123456789";
    let mut frame = [0; 17];
    assert_eq!(encode_frame(payload, &mut frame), Ok(frame.len()));
    let reference = u32::from_le_bytes(frame[13..].try_into().unwrap());
    assert_eq!(reference, 0xcbf4_3926);

    for cuts in 0..(1 << (payload.len() - 1)) {
        let mut crc = PayloadCrc::new(payload.len()).unwrap();
        let mut start = 0;
        crc.update(&[]).unwrap();
        for end in 1..payload.len() {
            if cuts & (1 << (end - 1)) != 0 {
                crc.update(&payload[start..end]).unwrap();
                start = end;
            }
        }
        crc.update(&payload[start..]).unwrap();
        crc.update(&[]).unwrap();
        assert_eq!(crc.checksum(), Ok(reference), "partition {cuts:#010b}");
    }
}
