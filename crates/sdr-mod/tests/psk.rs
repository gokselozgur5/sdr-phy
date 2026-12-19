use sdr_dsp::Iq32;
use sdr_mod::Psk;

fn check_constellation<const N: usize>(mapper: Psk, bits: &[u8], expected: [(f32, f32); N]) {
    let mut symbols = [Iq32::default(); N];
    assert_eq!(mapper.map_bits(bits, &mut symbols), Ok(N));
    for (symbol, (i, q)) in symbols.iter().zip(expected) {
        assert!((symbol.re - i).abs() <= f32::EPSILON);
        assert!((symbol.im - q).abs() <= f32::EPSILON);
    }
    let average_power = symbols.iter().map(|symbol| symbol.norm_sqr()).sum::<f32>() / N as f32;
    assert!((average_power - 1.0).abs() <= f32::EPSILON);
}

#[test]
fn bpsk_matches_literal_constellation() {
    assert_eq!(Psk::Bpsk.bits_per_symbol(), 1);
    check_constellation(Psk::Bpsk, &[0, 1], [(1.0, 0.0), (-1.0, 0.0)]);
}

#[test]
fn qpsk_matches_literal_gray_constellation() {
    assert_eq!(Psk::Qpsk.bits_per_symbol(), 2);
    let amplitude = 70_710_678.0 / 100_000_000.0;
    check_constellation(
        Psk::Qpsk,
        &[0, 0, 0, 1, 1, 1, 1, 0],
        [
            (amplitude, amplitude),
            (amplitude, -amplitude),
            (-amplitude, -amplitude),
            (-amplitude, amplitude),
        ],
    );
}
