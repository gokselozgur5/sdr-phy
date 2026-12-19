use sdr_dsp::{DspBlock, Iq32, NcoMixer, PhyError};

const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };
const I: Iq32 = Iq32 { re: 0.0, im: 1.0 };

#[test]
fn quarter_turn_mixes_with_positive_rotation() {
    let mut output = [Iq32::default(); 4];
    let mut mixer = NcoMixer::new(8.0, 2.0).unwrap();
    assert_eq!(mixer.process(&[ONE; 4], &mut output), Ok(4));
    for (actual, expected) in output.into_iter().zip([
        ONE,
        I,
        Iq32 { re: -1.0, im: 0.0 },
        Iq32 { re: 0.0, im: -1.0 },
    ]) {
        assert!((actual.re - expected.re).abs() <= 2e-6, "{actual:?}");
        assert!((actual.im - expected.im).abs() <= 2e-6, "{actual:?}");
    }
}

fn sample(mixer: &mut NcoMixer) -> Iq32 {
    let mut output = [Iq32::default()];
    assert_eq!(mixer.process(&[ONE], &mut output), Ok(1));
    output[0]
}

#[test]
fn short_buffer_preserves_output_and_phase() {
    let mut mixer = NcoMixer::new(8.0, 2.0).unwrap();
    let mut reference = NcoMixer::new(8.0, 2.0).unwrap();
    assert_eq!(sample(&mut mixer), sample(&mut reference));
    let mut output = [ONE];
    assert_eq!(
        mixer.process(&[ONE; 2], &mut output),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1
        })
    );
    assert_eq!(output, [ONE]);
    assert_eq!(sample(&mut mixer), sample(&mut reference));
}
