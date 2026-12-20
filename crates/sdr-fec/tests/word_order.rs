use sdr_dsp::Iq32;
use sdr_fec::ConvolutionalEncoder;

fn gray_axis(sign: u8, magnitude: u8) -> f32 {
    let scale = 10.0_f32.sqrt().recip();
    (1.0 - 2.0 * f32::from(sign)) * (3.0 - 2.0 * f32::from(magnitude)) * scale
}

fn map_gray_word(bits: [u8; 4]) -> Iq32 {
    Iq32 {
        re: gray_axis(bits[0], bits[1]),
        im: gray_axis(bits[2], bits[3]),
    }
}

fn recover_soft_word(symbol: Iq32) -> [f32; 4] {
    let midpoint = 2.0 * 10.0_f32.sqrt().recip();
    [
        symbol.re,
        symbol.re.abs() - midpoint,
        symbol.im,
        symbol.im.abs() - midpoint,
    ]
}

fn encode_pair(payload: [u8; 2]) -> [u8; 4] {
    let mut encoded = [0; 4];
    assert_eq!(
        ConvolutionalEncoder::new().encode(&payload, &mut encoded),
        Ok(4)
    );
    encoded
}

#[test]
fn asymmetric_payload_survives_gray_symbol_packing() {
    // [1, 0] is the shortest payload whose octal 171 and 133 outputs differ.
    // Independent XOR of the documented taps yields the pairs 11 then 10.
    let packed = encode_pair([1, 0]);
    let recovered = recover_soft_word(map_gray_word(packed));
    let literal = [1_u8, 1, 1, 0];
    for (soft, bit) in recovered.into_iter().zip(literal) {
        assert_eq!(soft < 0.0, bit == 1);
    }
}

#[test]
fn swapped_generators_miss_the_literal_soft_positions() {
    let packed = encode_pair([1, 0]);
    let swapped = [packed[1], packed[0], packed[3], packed[2]];
    let recovered = recover_soft_word(map_gray_word(swapped));
    let swapped_literal = [1_u8, 1, 0, 1];
    let literal = [1_u8, 1, 1, 0];
    for (soft, bit) in recovered.into_iter().zip(swapped_literal) {
        assert_eq!(soft < 0.0, bit == 1);
    }
    assert!(recovered
        .into_iter()
        .zip(literal)
        .any(|(soft, bit)| (soft < 0.0) != (bit == 1)));
}
