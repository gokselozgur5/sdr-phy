use sdr_dsp::{Iq32, PhyError};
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

#[test]
fn incomplete_group_leaves_output_untouched_and_can_be_retried() {
    let sentinel = Iq32 { re: 17.0, im: 9.0 };
    let mut output = [sentinel; 3];
    let bits = [0, 1, 1, 0];
    assert_eq!(
        Psk::Qpsk.map_bits(&bits[..3], &mut output),
        Err(PhyError::InvalidParameter("incomplete bit group"))
    );
    assert_eq!(output, [sentinel; 3]);

    assert_eq!(Psk::Qpsk.map_bits(&bits, &mut output), Ok(2));
    assert!(output[0].re > 0.0 && output[0].im < 0.0);
    assert!(output[1].re < 0.0 && output[1].im > 0.0);
    assert_eq!(output[2], sentinel);
}

#[test]
fn invalid_bits_and_short_output_leave_output_untouched() {
    let sentinel = Iq32 { re: 17.0, im: 9.0 };
    for (mapper, invalid, valid) in [
        (Psk::Bpsk, &[0, 2][..], &[0, 1][..]),
        (Psk::Qpsk, &[0, 1, 1, u8::MAX][..], &[0, 1, 1, 0][..]),
    ] {
        let mut output = [sentinel; 2];
        assert_eq!(
            mapper.map_bits(invalid, &mut output),
            Err(PhyError::InvalidParameter("bits"))
        );
        assert_eq!(output, [sentinel; 2]);
        assert_eq!(
            mapper.map_bits(valid, &mut output[..1]),
            Err(PhyError::BufferTooSmall {
                required: 2,
                provided: 1,
            })
        );
        assert_eq!(output, [sentinel; 2]);
        assert_eq!(mapper.map_bits(&[], &mut output), Ok(0));
        assert_eq!(output, [sentinel; 2]);
        assert_eq!(mapper.map_bits(&[], &mut []), Ok(0));
    }
}
