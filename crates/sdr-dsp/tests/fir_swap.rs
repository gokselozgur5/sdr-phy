use sdr_dsp::{DspBlock, Fir, Iq32, PhyError};

fn real(value: f32) -> Iq32 {
    Iq32 { re: value, im: 0.0 }
}

#[test]
fn a_switch_applies_the_new_taps_to_the_retained_history() {
    let mut fir = Fir::new(&[1.0, 0.0]).unwrap();
    let mut output = [real(0.0); 2];
    assert_eq!(fir.process(&[1.0, 2.0].map(real), &mut output), Ok(2));
    assert_eq!(output, [1.0, 2.0].map(real));
    assert_eq!(fir.switch_taps(&[0.0, 1.0]), Ok(()));
    assert_eq!(fir.process(&[3.0, 4.0].map(real), &mut output), Ok(2));
    assert_eq!(output, [2.0, 3.0].map(real));
}
