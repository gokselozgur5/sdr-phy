use sdr_channel::phase::PhaseNoise;
use sdr_dsp::{DspBlock, Iq32};

const SEED: u64 = 0x5344_525F_5048_5931;
const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };

fn close(actual: Iq32, expected: Iq32) {
    assert!((actual.re - expected.re).abs() <= 2e-6, "{actual:?}");
    assert!((actual.im - expected.im).abs() <= 2e-6, "{actual:?}");
}

#[test]
fn noiseless_cfo_matches_rotating_tone() {
    let mut tone = PhaseNoise::new(SEED, 8.0, 2.0, 0.0).unwrap();
    let mut output = [Iq32::default(); 4];
    assert_eq!(tone.process(&[ONE; 4], &mut output).unwrap(), 4);
    let expected = [
        ONE,
        Iq32 { re: 0.0, im: 1.0 },
        Iq32 { re: -1.0, im: 0.0 },
        Iq32 { re: 0.0, im: -1.0 },
    ];
    for (actual, want) in output.into_iter().zip(expected) {
        close(actual, want);
    }
}
