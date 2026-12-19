use sdr_dsp::{Iq32, PhyError};
use sdr_mod::Qam16;

#[test]
fn all_labels_form_a_unit_energy_gray_grid() {
    let mut bits = [0; 64];
    for (label, group) in (0_u8..16).zip(bits.as_chunks_mut::<4>().0) {
        group.copy_from_slice(&[
            (label >> 3) & 1,
            (label >> 2) & 1,
            (label >> 1) & 1,
            label & 1,
        ]);
    }
    let mut symbols = [Iq32::default(); 16];
    assert_eq!(Qam16.bits_per_symbol(), 4);
    assert_eq!(Qam16.map_bits(&bits, &mut symbols), Ok(16));

    let average_energy = symbols.iter().map(|symbol| symbol.norm_sqr()).sum::<f32>() / 16.0;
    assert!((average_energy - 1.0).abs() < 1e-6);

    for fixed_pair in 0..4 {
        for axis_shift in [0, 2] {
            let fixed_shift = 2 - axis_shift;
            let mut axis_labels =
                [0, 1, 2, 3].map(|pair| (pair << axis_shift) | (fixed_pair << fixed_shift));
            let coordinates = |label: usize| {
                let Iq32 { re, im } = symbols[label];
                if axis_shift == 2 {
                    (re, im)
                } else {
                    (im, re)
                }
            };
            axis_labels.sort_by(|&a, &b| coordinates(a).0.total_cmp(&coordinates(b).0));
            for neighbors in axis_labels.windows(2) {
                let (a, b) = (neighbors[0], neighbors[1]);
                let (level_a, fixed_a) = coordinates(a);
                let (level_b, fixed_b) = coordinates(b);
                assert!((level_b - level_a - 0.632_455_5).abs() < 1e-6);
                assert!((fixed_a - fixed_b).abs() < 1e-6);
                assert_eq!((a ^ b).count_ones(), 1);
            }
        }
    }
}

#[test]
fn literal_corner_labels_match_axis_order_and_bit_significance() {
    let bits = [
        0, 0, 0, 0, // +I, +Q
        0, 0, 1, 0, // +I, -Q
        1, 0, 0, 0, // -I, +Q
        1, 0, 1, 0, // -I, -Q
    ];
    let corner = 0.948_683_3;
    let expected = [
        (corner, corner),
        (corner, -corner),
        (-corner, corner),
        (-corner, -corner),
    ];
    let mut symbols = [Iq32::default(); 4];
    assert_eq!(Qam16.map_bits(&bits, &mut symbols), Ok(4));
    for (symbol, (i, q)) in symbols.iter().zip(expected) {
        assert!((symbol.re - i).abs() < 1e-6);
        assert!((symbol.im - q).abs() < 1e-6);
    }
}

#[test]
fn mapping_errors_leave_output_untouched_and_allow_retry() {
    let sentinel = Iq32 { re: 17.0, im: 9.0 };
    let mut output = [sentinel; 3];
    let bits = [0, 0, 0, 0, 1, 0, 1, 0];
    assert_eq!(
        Qam16.map_bits(&bits[..7], &mut output),
        Err(PhyError::InvalidParameter("incomplete bit group"))
    );
    assert_eq!(output, [sentinel; 3]);

    let mut invalid = bits;
    invalid[7] = u8::MAX;
    assert_eq!(
        Qam16.map_bits(&invalid, &mut output),
        Err(PhyError::InvalidParameter("bits"))
    );
    assert_eq!(output, [sentinel; 3]);

    assert_eq!(
        Qam16.map_bits(&bits, &mut output[..1]),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(output, [sentinel; 3]);

    assert_eq!(Qam16.map_bits(&[], &mut output), Ok(0));
    assert_eq!(output, [sentinel; 3]);
    assert_eq!(Qam16.map_bits(&[], &mut []), Ok(0));

    assert_eq!(Qam16.map_bits(&bits, &mut output), Ok(2));
    assert!(output[0].re > 0.0 && output[0].im > 0.0);
    assert!(output[1].re < 0.0 && output[1].im < 0.0);
    assert_eq!(output[2], sentinel);
}
