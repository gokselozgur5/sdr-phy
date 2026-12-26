use sdr_dsp::{Iq32, PhyError};
use sdr_mod::{map_packed_bits, ConstellationMapper, Psk, Qam16};

const SENTINEL: Iq32 = Iq32 { re: 3.0, im: 4.0 };

#[test]
fn maps_packed_bytes_in_bit_order_at_every_supported_width() {
    let bytes = [0x80, 0x01, 0x96];
    let bits = [
        0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 1, 0, 0, 1,
    ];
    for mapper in [&Psk::Bpsk as &dyn ConstellationMapper, &Psk::Qpsk, &Qam16] {
        let mut expected = [SENTINEL; 25];
        let mut actual = expected;
        let count = mapper.map_bits(&bits, &mut expected).unwrap();
        assert_eq!(count, bits.len() / mapper.bits_per_symbol());

        let result = map_packed_bits(mapper, &bytes, bits.len(), &mut actual, &mut []);
        assert_eq!(result, Ok((count, 0)));
        assert_eq!(actual, expected);
    }
}

#[test]
fn honors_valid_bit_count_and_returns_only_the_partial_group() {
    let mut actual = [SENTINEL; 3];
    let mut expected = actual;
    Qam16
        .map_bits(&[0, 1, 1, 0, 1, 0, 0, 1], &mut expected)
        .unwrap();

    // Two bits of the second byte are valid. Its high bits, the third byte
    // and the spare output slots must stay out of the result.
    let mut rest = [9; 3];
    let result = map_packed_bits(&Qam16, &[0x96, 0xfe, 0xff], 10, &mut actual, &mut rest);
    assert_eq!(result, Ok((2, 2)));
    assert_eq!(rest, [0, 1, 9]);
    assert_eq!(actual, expected);

    let result = map_packed_bits(&Qam16, &[0x02], 2, &mut [], &mut rest);
    assert_eq!(result, Ok((0, 2)));
    assert_eq!(rest, [0, 1, 9]);
    let result = map_packed_bits(&Qam16, &[], 0, &mut [], &mut []);
    assert_eq!(result, Ok((0, 0)));
}

#[test]
fn rejects_invalid_lengths_and_short_buffers_before_writing() {
    let mut symbols = [SENTINEL];
    let mut rest = [9];
    let result = map_packed_bits(&Qam16, &[0xff], 9, &mut symbols, &mut rest);
    assert_eq!(result, Err(PhyError::InvalidParameter("bit_len")));
    let short = |required| {
        Err(PhyError::BufferTooSmall {
            required,
            provided: 1,
        })
    };
    let result = map_packed_bits(&Qam16, &[0xff], 8, &mut symbols, &mut rest);
    assert_eq!(result, short(2));
    let result = map_packed_bits(&Qam16, &[0xff], 6, &mut symbols, &mut rest);
    assert_eq!(result, short(2));
    assert_eq!(symbols, [SENTINEL]);
    assert_eq!(rest, [9]);
}

#[test]
fn keeps_bit_order_across_internal_blocks() {
    let bytes: Vec<u8> = (0..25_u8)
        .map(|i| i.wrapping_mul(37).wrapping_add(11))
        .collect();
    let bits: Vec<u8> = (0..198).map(|i| (bytes[i / 8] >> (i % 8)) & 1).collect();
    for mapper in [&Psk::Bpsk as &dyn ConstellationMapper, &Psk::Qpsk, &Qam16] {
        let complete = bits.len() - bits.len() % mapper.bits_per_symbol();
        let mut expected = [SENTINEL; 199];
        let mut actual = expected;
        let count = mapper.map_bits(&bits[..complete], &mut expected).unwrap();

        let mut rest = [9; 4];
        let result = map_packed_bits(mapper, &bytes, bits.len(), &mut actual, &mut rest);
        assert_eq!(result, Ok((count, bits.len() - complete)));
        assert_eq!(rest[..bits.len() - complete], bits[complete..]);
        assert_eq!(actual, expected);
    }
}

struct Width(usize);

impl ConstellationMapper for Width {
    fn bits_per_symbol(&self) -> usize {
        self.0
    }
    fn map_bits(&self, _: &[u8], _: &mut [Iq32]) -> Result<usize, PhyError> {
        unreachable!("unsupported widths must not reach the mapper")
    }
    fn demap_llr(&self, _: &[Iq32], _: f32, _: &mut [f32]) -> Result<usize, PhyError> {
        unreachable!("packing never demaps")
    }
}

#[test]
fn rejects_unsupported_mapper_widths() {
    for width in [0, 65] {
        let result = map_packed_bits(&Width(width), &[], 0, &mut [], &mut []);
        let expected = Err(PhyError::InvalidParameter("bits per symbol"));
        assert_eq!(result, expected);
    }
}

struct FailsShortBlock;

impl ConstellationMapper for FailsShortBlock {
    fn bits_per_symbol(&self) -> usize {
        1
    }
    fn map_bits(&self, bits: &[u8], symbols: &mut [Iq32]) -> Result<usize, PhyError> {
        if bits.len() != 64 {
            return Err(PhyError::InvalidParameter("short block"));
        }
        symbols.fill(Iq32 { re: 1.0, im: 0.0 });
        Ok(symbols.len())
    }
    fn demap_llr(&self, _: &[Iq32], _: f32, _: &mut [f32]) -> Result<usize, PhyError> {
        unreachable!("packing never demaps")
    }
}

#[test]
fn leaves_outputs_unchanged_when_a_later_block_fails() {
    let mut symbols = [SENTINEL; 65];
    let mut rest = [9; 1];
    let result = map_packed_bits(&FailsShortBlock, &[0; 9], 65, &mut symbols, &mut rest);
    assert_eq!(result, Err(PhyError::InvalidParameter("short block")));
    assert_eq!(symbols, [SENTINEL; 65]);
    assert_eq!(rest, [9]);
}
