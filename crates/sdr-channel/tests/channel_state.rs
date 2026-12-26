use sdr_channel::fading::{DelayedPath, RicianChannel};
use sdr_channel::phase::PhaseNoise;
use sdr_dsp::{DspBlock, Iq32, PhyError};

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

#[test]
fn phase_noise_stream_resumes_exactly() {
    let new = || PhaseNoise::new(SEED, 1000.0, 125.0, 0.2).unwrap();
    let mut original = new();
    run(&mut original, &[ONE; 3]);
    let state = original.checkpoint();
    let mut resumed = new();
    resumed.restore(&state).unwrap();
    assert_eq!(run(&mut resumed, &[ONE; 4]), run(&mut original, &[ONE; 4]));
}

#[test]
fn phase_rejects_other_settings_without_changes() {
    let mut source = PhaseNoise::new(SEED, 1000.0, 125.0, 0.2).unwrap();
    run(&mut source, &[ONE; 3]);
    let state = source.checkpoint();
    for (seed, cfo, std) in [(1, 125.0, 0.2), (SEED, 250.0, 0.2), (SEED, 125.0, 0.3)] {
        let new = || PhaseNoise::new(seed, 1000.0, cfo, std).unwrap();
        let (mut target, mut control) = (new(), new());
        run(&mut target, &[ONE]);
        run(&mut control, &[ONE]);
        let refused = Err(PhyError::InvalidParameter("checkpoint"));
        assert_eq!(target.restore(&state), refused);
        assert_eq!(run(&mut target, &[ONE; 2]), run(&mut control, &[ONE; 2]));
    }
}

fn faded(seed: u64, delay: usize) -> RicianChannel {
    let paths = [0, delay].map(|delay| DelayedPath { delay, power: 0.5 });
    RicianChannel::new(seed, 3.0, &paths).unwrap()
}

fn samples() -> [Iq32; 5] {
    [1.0, 2.0, 3.0, 4.0, 5.0].map(|re| Iq32 { re, im: -re })
}

#[test]
fn delayed_taps_resume_exactly() {
    let input = samples();
    let whole = run(&mut faded(SEED, 2), &input);
    let mut original = faded(SEED, 2);
    run(&mut original, &input[..3]);
    let mut resumed = faded(SEED, 2);
    resumed.restore(&original.checkpoint()).unwrap();
    assert_eq!(run(&mut resumed, &input[3..]), whole[3..]);
}

#[test]
fn fading_rejects_other_settings_without_changes() {
    let input = samples();
    let mut source = faded(SEED, 2);
    run(&mut source, &input[..3]);
    let state = source.checkpoint();
    for (seed, delay) in [(1, 2), (SEED, 1), (SEED, 3)] {
        let (mut target, mut control) = (faded(seed, delay), faded(seed, delay));
        run(&mut target, &input[..2]);
        run(&mut control, &input[..2]);
        let refused = Err(PhyError::InvalidParameter("checkpoint"));
        assert_eq!(target.restore(&state), refused);
        assert_eq!(run(&mut target, &input), run(&mut control, &input));
    }
}
