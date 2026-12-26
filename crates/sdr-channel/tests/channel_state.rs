use sdr_channel::phase::PhaseNoise;
use sdr_dsp::{DspBlock, Iq32};

const SEED: u64 = 0x5344_525F_5048_5931;
const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };

fn run(block: &mut impl DspBlock<In = Iq32, Out = Iq32>, input: &[Iq32]) -> Vec<Iq32> {
    let mut output = vec![Iq32::default(); input.len()];
    block.process(input, &mut output).unwrap();
    output
}

#[test]
fn phase_resumes_at_the_saved_angle() {
    let new = || PhaseNoise::new(SEED, 1000.0, 125.0, 0.0).unwrap();
    let mut original = new();
    run(&mut original, &[ONE; 3]);
    let mut resumed = new();
    resumed.restore(&original.checkpoint()).unwrap();
    let out = run(&mut resumed, &[ONE])[0];
    assert!(
        (out.re + std::f32::consts::FRAC_1_SQRT_2).abs() <= 2e-6,
        "{out:?}"
    );
    assert!(
        (out.im - std::f32::consts::FRAC_1_SQRT_2).abs() <= 2e-6,
        "{out:?}"
    );
}
