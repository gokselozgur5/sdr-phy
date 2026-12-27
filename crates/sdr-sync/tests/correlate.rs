use sdr_dsp::{DspBlock, Iq32, PhyError};
use sdr_sync::correlate::{score, score_scalar, WIDTH};
use sdr_sync::preamble::{PreambleDetector, PreamblePeak};

const SEED: u64 = 0x5344_525F_5048_5931;

fn mix(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut bits = *state;
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (((bits ^ (bits >> 31)) >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
}

fn recording() -> (Vec<Iq32>, Vec<Iq32>) {
    let reference: Vec<_> = (0..13)
        .map(|i| Iq32 {
            re: (0.37 * i as f64).cos() as f32,
            im: (0.37 * i as f64).sin() as f32,
        })
        .collect();
    let mut state = SEED;
    let mut samples: Vec<_> = (0..80)
        .map(|_| {
            let radius = (-2.0 * mix(&mut state).ln()).sqrt();
            let (sin, cos) = (std::f64::consts::TAU * mix(&mut state)).sin_cos();
            Iq32 {
                re: (0.15 * radius * cos) as f32,
                im: (0.15 * radius * sin) as f32,
            }
        })
        .collect();
    for (offset, tap) in reference.iter().enumerate() {
        samples[11 + offset].re += tap.re;
        samples[11 + offset].im += tap.im;
    }
    (reference, samples)
}

fn peaks(
    reference: &[Iq32],
    samples: &[Iq32],
    energy: f64,
    kernel: fn(&[Iq32], &[Iq32], f64) -> f64,
) -> Vec<usize> {
    (0..=samples.len() - reference.len())
        .filter(|&start| kernel(reference, &samples[start..start + reference.len()], energy) >= 0.7)
        .collect()
}

#[test]
fn matches_scalar_scores_on_seeded_noise() {
    let (reference, samples) = recording();
    let energy = reference.iter().fold(0.0, |sum, s| {
        sum + f64::from(s.re).powi(2) + f64::from(s.im).powi(2)
    });
    for start in 0..=samples.len() - reference.len() {
        let window = &samples[start..start + reference.len()];
        let vector = score(&reference, window, energy);
        let scalar = score_scalar(&reference, window, energy);
        assert_eq!(vector, scalar, "seed {SEED:#018x} lag {start}");
    }
}

#[test]
fn matches_scalar_peaks_on_seeded_noise() {
    let (reference, samples) = recording();
    let energy = reference.iter().fold(0.0, |sum, s| {
        sum + f64::from(s.re).powi(2) + f64::from(s.im).powi(2)
    });
    let vector_peaks = peaks(&reference, &samples, energy, score);
    let scalar_peaks = peaks(&reference, &samples, energy, score_scalar);
    assert_eq!(vector_peaks, scalar_peaks, "seed {SEED:#018x}");
    assert!(
        vector_peaks.contains(&11),
        "seed {SEED:#018x} {vector_peaks:?}"
    );
}

#[test]
fn matches_scalar_on_nonaligned_slices_and_short_tails() {
    let (reference, samples) = recording();
    let energy = reference.iter().fold(0.0, |sum, s| {
        sum + f64::from(s.re).powi(2) + f64::from(s.im).powi(2)
    });
    for origin in 1..WIDTH {
        let slice = &samples[origin..];
        for start in 0..=slice.len() - reference.len() {
            let window = &slice[start..start + reference.len()];
            assert_eq!(
                score(&reference, window, energy),
                score_scalar(&reference, window, energy),
                "seed {SEED:#018x} origin {origin} lag {start}"
            );
        }
    }
    for len in [1, WIDTH - 1, WIDTH + 1, reference.len()] {
        let window = &samples[1..1 + len];
        let taps = &reference[..len];
        let tap_energy = taps.iter().fold(0.0, |sum, s| {
            sum + f64::from(s.re).powi(2) + f64::from(s.im).powi(2)
        });
        assert_eq!(
            score(taps, window, tap_energy),
            score_scalar(taps, window, tap_energy)
        );
    }
}

#[test]
fn short_output_preserves_detector_state_on_the_seeded_recording() {
    let (reference, samples) = recording();
    let mut detector = PreambleDetector::new(&reference, 0.7).unwrap();
    let sentinel = PreamblePeak {
        start: u64::MAX,
        score: 0.0,
    };
    let mut output = [sentinel];
    assert_eq!(
        detector.process(&samples, &mut []),
        Err(PhyError::BufferTooSmall {
            required: 1,
            provided: 0,
        })
    );
    assert_eq!(output, [sentinel]);
    assert_eq!(detector.process(&samples, &mut output), Ok(1));
    assert_eq!(output[0].start, 11);
}

const UNIT: [Iq32; 8] = [Iq32 { re: 1.0, im: 0.0 }; 8];

fn assert_zero(reference: &[Iq32], samples: &[Iq32], energy: f64) {
    assert_eq!(score(reference, samples, energy), 0.0, "vector {energy}");
    let scalar = score_scalar(reference, samples, energy);
    assert_eq!(scalar, 0.0, "scalar {energy}");
}

#[test]
fn non_finite_input_scores_zero() {
    for bad in [f32::NAN, f32::INFINITY] {
        let mut broken = UNIT;
        broken[5].re = bad;
        assert_zero(&UNIT, &broken, 8.0);
        assert_zero(&broken, &UNIT, 8.0);
    }
}

#[test]
fn invalid_reference_energy_scores_zero() {
    for energy in [0.0, -8.0, f64::NAN, f64::INFINITY] {
        assert_zero(&UNIT, &UNIT, energy);
    }
}

#[test]
fn mismatched_lengths_follow_one_rule() {
    assert_zero(&UNIT, &UNIT[..6], 8.0);
    assert_zero(&UNIT[..6], &UNIT, 8.0);
}
