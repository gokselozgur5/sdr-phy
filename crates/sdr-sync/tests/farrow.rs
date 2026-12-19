use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::farrow::CubicFarrow;

#[test]
fn integer_positions_return_the_selected_sample_exactly() {
    let large = Iq32 {
        re: f32::MAX,
        im: -f32::MAX,
    };
    let first = Iq32 { re: 1.0, im: -2.0 };
    let second = Iq32 { re: -3.0, im: 4.0 };
    let input = [large, first, second, large];

    for (fraction, expected) in [(0.0, first), (1.0, second)] {
        let mut filter = CubicFarrow::new(fraction).unwrap();
        let mut output = [Iq32::default()];
        assert_eq!(filter.process(&input, &mut output), Ok(1));
        assert_eq!(output, [expected]);
    }
}
