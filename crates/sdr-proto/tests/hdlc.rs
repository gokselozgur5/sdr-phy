use sdr_proto::crc16_hdlc;

fn with_fcs(payload: &[u8]) -> Vec<u8> {
    let mut frame = payload.to_vec();
    frame.extend_from_slice(&crc16_hdlc(payload).to_le_bytes());
    frame
}

fn push_flag(bits: &mut Vec<u8>) {
    bits.extend_from_slice(&[0, 1, 1, 1, 1, 1, 1, 0]);
}

fn stuff_frame(frame: &[u8], bits: &mut Vec<u8>) {
    let mut ones = 0u8;
    for &byte in frame {
        for i in 0..8 {
            let bit = (byte >> i) & 1;
            bits.push(bit);
            if bit == 1 {
                ones += 1;
                if ones == 5 {
                    bits.push(0);
                    ones = 0;
                }
            } else {
                ones = 0;
            }
        }
    }
}
