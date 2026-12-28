use sdr_channel::phase::PhaseNoise;
use sdr_channel::random::RandomSource;
use sdr_dsp::{DspBlock, Iq32, PhyError};
use std::f64::consts::TAU;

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

fn open_unit(word: u64) -> f64 {
    ((word >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
}

fn gaussian(rng: &mut RandomSource) -> f64 {
    let radius = (-2.0 * open_unit(rng.next_u64()).ln()).sqrt();
    radius * (TAU * open_unit(rng.next_u64())).cos()
}

#[test]
fn seeded_phase_recurrence_matches_independent_walk() {
    let input = [Iq32 { re: 0.75, im: -0.5 }; 6];
    let mut channel = PhaseNoise::new(SEED, 8.0, 1.3, 0.05).unwrap();
    let mut actual = [Iq32::default(); 6];
    assert_eq!(channel.process(&input, &mut actual).unwrap(), 6);
    let mut rng = RandomSource::new(SEED);
    let mut phase = 0.0;
    for (sample, got) in input.iter().zip(actual) {
        let (sin, cos) = (phase * TAU).sin_cos();
        close(
            got,
            *sample
                * Iq32 {
                    re: cos as f32,
                    im: sin as f32,
                },
        );
        phase = (phase + 1.3 / 8.0 + 0.05 * gaussian(&mut rng) / TAU).rem_euclid(1.0);
    }
}

#[test]
fn chunks_keep_phase_and_reset_replays() {
    let input = [Iq32 { re: 0.5, im: -0.25 }; 5];
    let mut whole = PhaseNoise::new(SEED, 8.0, 1.3, 0.05).unwrap();
    let mut split = PhaseNoise::new(SEED, 8.0, 1.3, 0.05).unwrap();
    let mut expected = [Iq32::default(); 5];
    let mut actual = [Iq32::default(); 5];
    assert_eq!(whole.process(&input, &mut expected).unwrap(), 5);
    assert_eq!(split.process(&input[..2], &mut actual[..2]).unwrap(), 2);
    assert_eq!(split.process(&input[2..], &mut actual[2..]).unwrap(), 3);
    assert_eq!(actual, expected);

    let sentinel = Iq32 { re: 7.0, im: 8.0 };
    let mut held = [sentinel; 5];
    let mut live = PhaseNoise::new(SEED, 8.0, 1.3, 0.05).unwrap();
    assert_eq!(
        live.process(&input, &mut held[..2]),
        Err(PhyError::BufferTooSmall {
            required: 5,
            provided: 2,
        })
    );
    assert_eq!(held, [sentinel; 5]);
    assert_eq!(live.process(&input, &mut held).unwrap(), 5);
    assert_eq!(held, expected);
    live.reset();
    let mut replay = [sentinel; 5];
    assert_eq!(live.process(&input, &mut replay).unwrap(), 5);
    assert_eq!(replay, expected);
}

#[test]
fn phase_increment_variance_matches_phase_std() {
    let input = vec![ONE; 100_001];
    let mut output = vec![Iq32::default(); input.len()];
    let mut channel = PhaseNoise::new(SEED, 8.0, 0.0, 0.01).unwrap();
    assert_eq!(channel.process(&input, &mut output).unwrap(), input.len());
    let sum: f64 = output
        .windows(2)
        .map(|pair| {
            let step = pair[1] * pair[0].conj();
            f64::from(step.im).atan2(f64::from(step.re)).powi(2)
        })
        .sum();
    let mean_square = sum / (output.len() - 1) as f64;
    assert!((mean_square - 1e-4).abs() <= 3e-6, "{mean_square}");
}
