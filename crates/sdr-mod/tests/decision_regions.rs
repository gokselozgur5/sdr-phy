use sdr_dsp::Iq32;
use sdr_mod::Qam16;

#[test]
fn gray_decisions_change_one_bit_at_each_boundary() {
    let scale = 1.0 / 10.0_f32.sqrt();
    // Axis decisions from left to right, in [sign, magnitude] order.
    let levels = [(-3.0, [1, 0]), (-1.0, [1, 1]), (1.0, [0, 1]), (3.0, [0, 0])];
    for (boundary, adjacent) in [-2.0, 0.0, 2.0].into_iter().zip(levels.windows(2)) {
        for (fixed, fixed_bits) in levels {
            for (offset, (_, moving_bits)) in [-0.001, 0.001].into_iter().zip(adjacent) {
                let moving = (boundary + offset) * scale;
                let fixed_axis = fixed * scale;
                for (re, im, i_bits, q_bits) in [
                    (moving, fixed_axis, *moving_bits, fixed_bits),
                    (fixed_axis, moving, fixed_bits, *moving_bits),
                ] {
                    let symbol = Iq32 { re, im };
                    let mut llrs = [0.0; 4];
                    assert_eq!(Qam16.demap_maxlog(&[symbol], 0.25, &mut llrs), Ok(4));
                    let expected = [i_bits[0], i_bits[1], q_bits[0], q_bits[1]];
                    for (bit, (llr, decision)) in llrs.into_iter().zip(expected).enumerate() {
                        assert!(
                            llr.is_finite() && if decision == 0 { llr > 0.0 } else { llr < 0.0 },
                            "{symbol:?}, bit {bit}: expected {decision}, got LLR {llr}"
                        );
                    }
                }
            }
        }
    }
}
