use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::correlate::{score, score_scalar};
use sdr_sync::preamble::{PreambleDetector, PreamblePeak};

const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };
const I: Iq32 = Iq32 { re: 0.0, im: 1.0 };
const SILENCE: Iq32 = Iq32 { re: 0.0, im: 0.0 };
const REFERENCE: [Iq32; 4] = [ONE, I, ONE, ONE];

fn energy(samples: &[Iq32]) -> f64 {
    samples.iter().fold(0.0, |sum, sample| {
        sum + f64::from(sample.re).powi(2) + f64::from(sample.im).powi(2)
    })
}

fn scaled(amplitude: f32) -> [Iq32; 4] {
    REFERENCE.map(|sample| Iq32 {
        re: sample.re * amplitude,
        im: sample.im * amplitude,
    })
}

#[test]
fn same_reference_matches_across_constant_amplitudes() {
    let tap_energy = energy(&REFERENCE);
    let quiet = scaled(1.0e-3);
    let loud = scaled(1.0e3);
    let quiet_score = score(&REFERENCE, &quiet, tap_energy);
    let loud_score = score(&REFERENCE, &loud, tap_energy);
    assert_eq!(quiet_score, loud_score);
    assert!((quiet_score - 1.0).abs() <= 1.0e-6);
    assert_eq!(score_scalar(&REFERENCE, &quiet, tap_energy), quiet_score);
    assert_eq!(score_scalar(&REFERENCE, &loud, tap_energy), loud_score);

    for window in [quiet, loud] {
        let mut detector = PreambleDetector::new(&REFERENCE, 0.99).unwrap();
        let mut output = [PreamblePeak {
            start: u64::MAX,
            score: 0.0,
        }];
        assert_eq!(detector.process(&window, &mut output), Ok(1));
        assert_eq!(output[0].start, 0);
        assert!((output[0].score - 1.0).abs() <= 1.0e-6);
    }
}

#[test]
fn empty_energy_window_keeps_the_following_candidate() {
    let tap_energy = energy(&REFERENCE);
    let silent = [SILENCE; 4];
    assert_eq!(score(&REFERENCE, &silent, tap_energy), 0.0);
    assert_eq!(score_scalar(&REFERENCE, &silent, tap_energy), 0.0);

    let mut samples = silent.to_vec();
    samples.extend_from_slice(&REFERENCE);
    let mut detector = PreambleDetector::new(&REFERENCE, 0.99).unwrap();
    let mut output = [PreamblePeak {
        start: u64::MAX,
        score: 0.0,
    }];
    assert_eq!(detector.process(&samples, &mut output), Ok(1));
    assert_eq!(output[0].start, 4);
    assert!((output[0].score - 1.0).abs() <= f64::EPSILON);
}
