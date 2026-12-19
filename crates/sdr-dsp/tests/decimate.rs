use sdr_dsp::{Decimator, DspBlock, Iq32};

fn real(re: f32) -> Iq32 {
    Iq32 { re, im: 0.0 }
}

#[test]
fn retains_causal_outputs_at_indices_zero_and_two() {
    let mut decimator = Decimator::new(&[1.0, 2.0, -1.0], 2).unwrap();
    let input = [1.0, 2.0, 0.0, 0.0].map(real);
    let mut output = [real(99.0); 3];
    assert_eq!(decimator.process(&input, &mut output), Ok(2));
    assert_eq!(output, [1.0, 3.0, 99.0].map(real));
}
