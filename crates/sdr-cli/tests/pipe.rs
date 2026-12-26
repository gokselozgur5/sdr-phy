use sdr_cli::pipe::PipeReader;
use sdr_dsp::Iq32;
use std::io::{self, Read};

/// Header layout of `dongle_info_t`: magic `RTL0`, then two big-endian `u32` fields.
/// Source: <https://github.com/osmocom/rtl-sdr/blob/master/src/rtl_tcp.c>.
const HEADER: [u8; 12] = *b"RTL0\x00\x00\x00\x05\x00\x00\x00\x1d";

/// Returns at most one byte per read, the worst possible fragmentation.
struct OneByte(std::vec::IntoIter<u8>);

impl Read for OneByte {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        match (output.first_mut(), self.0.next()) {
            (Some(slot), Some(byte)) => *slot = byte,
            _ => return Ok(0),
        }
        Ok(1)
    }
}

fn framed(samples: &[u8]) -> OneByte {
    OneByte([&HEADER, samples].concat().into_iter())
}

#[test]
fn skips_a_split_rtl_tcp_header() {
    let mut reader = PipeReader::rtl_tcp(framed(&[0x00, 0xff, 0xff, 0x00]));
    let mut output = [Iq32::default(); 8];

    assert_eq!(reader.read(&mut output).expect("framed stream"), 2);
    assert_eq!(output[0], Iq32 { re: -1.0, im: 1.0 });
    assert_eq!(output[1], Iq32 { re: 1.0, im: -1.0 });
    assert_eq!(reader.offset(), 16);
}
