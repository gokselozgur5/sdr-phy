use sdr_dsp::Iq32;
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
