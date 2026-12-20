use sdr_channel::noise::AwgnChannel;
use sdr_dsp::{DspBlock, Iq32};

const SEED: u64 = 0x5344_525F_5048_5931;
const CORPUS: usize = 16_384;
const SIGMAS: f64 = 5.0;
const MAX_LAG: usize = 16;

fn sample_bound(count: usize) -> f64 {
    SIGMAS / (count as f64).sqrt()
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn covariance(left: &[f64], right: &[f64]) -> f64 {
    let mean_left = mean(left);
    let mean_right = mean(right);
    left.iter()
        .zip(right)
        .map(|(x, y)| (x - mean_left) * (y - mean_right))
        .sum::<f64>()
        / left.len() as f64
}

fn correlation(left: &[f64], right: &[f64]) -> f64 {
    let scale = (covariance(left, left) * covariance(right, right)).sqrt();
    covariance(left, right) / scale
}

fn lagged_correlation(left: &[f64], right: &[f64], lag: usize) -> f64 {
    correlation(&left[..left.len() - lag], &right[lag..])
}

fn pair_is_independent(left: &[f64], right: &[f64]) -> bool {
    let bound = sample_bound(left.len());
    let cov = covariance(left, right);
    let scale = (covariance(left, left) * covariance(right, right)).sqrt();
    cov.abs() < bound * scale && correlation(left, right).abs() < bound
}

fn streams_are_independent(left: &[f64], right: &[f64]) -> bool {
    if left.len() < 2 || !pair_is_independent(left, right) {
        return false;
    }
    for lag in 1..=MAX_LAG {
        if left.len() - lag < 2 {
            break;
        }
        let left_head = &left[..left.len() - lag];
        let right_head = &right[..right.len() - lag];
        if !pair_is_independent(left_head, &left[lag..])
            || !pair_is_independent(right_head, &right[lag..])
            || !pair_is_independent(left_head, &right[lag..])
            || !pair_is_independent(right_head, &left[lag..])
        {
            return false;
        }
    }
    true
}

#[test]
fn independent_moments_match_hand_computed_pairs() {
    let left = [1.0, -1.0, 1.0, -1.0];
    let orthogonal = [1.0, 1.0, -1.0, -1.0];
    assert_eq!(covariance(&left, &orthogonal), 0.0);
    assert_eq!(correlation(&left, &left), 1.0);
    assert_eq!(correlation(&left, &orthogonal), 0.0);
}

#[test]
fn sample_size_aware_bound_falls_below_one_at_twenty_six() {
    assert_eq!(sample_bound(10_000), 0.05);
    assert_eq!(sample_bound(25), 1.0);
    assert!(sample_bound(26) < 1.0);
    assert!(sample_bound(16_384) < sample_bound(1_024));
}

fn tiled_pair(count: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(count);
    let mut orthogonal = Vec::with_capacity(count);
    let mut copied = Vec::with_capacity(count);
    for index in 0..count {
        let value = if index % 2 == 0 { 1.0 } else { -1.0 };
        left.push(value);
        copied.push(value);
        orthogonal.push(if index % 4 < 2 { 1.0 } else { -1.0 });
    }
    (left, orthogonal, copied)
}

#[test]
fn copied_hand_stream_fails_zero_lag_independence() {
    let (left, orthogonal, copied) = tiled_pair(32);
    assert!(pair_is_independent(&left, &orthogonal));
    assert!(!pair_is_independent(&left, &copied));
    assert_eq!(correlation(&left, &copied), 1.0);
}

#[test]
fn lagged_correlation_matches_hand_computed_shifts() {
    let (left, orthogonal, _) = tiled_pair(32);
    assert_eq!(lagged_correlation(&left, &left, 1), -1.0);
    assert_eq!(lagged_correlation(&left, &left, 2), 1.0);
    assert_eq!(lagged_correlation(&left, &orthogonal, 0), 0.0);
}

#[test]
fn copied_hand_stream_fails_lagged_independence() {
    let (left, _, copied) = tiled_pair(32);
    assert!(!streams_are_independent(&left, &copied));
}

fn components(samples: &[Iq32]) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(samples.len());
    let mut right = Vec::with_capacity(samples.len());
    for sample in samples {
        left.push(f64::from(sample.re));
        right.push(f64::from(sample.im));
    }
    (left, right)
}

fn seeded_noise(count: usize) -> Vec<Iq32> {
    let zeros = vec![Iq32::default(); count];
    let mut output = vec![Iq32::default(); count];
    let mut channel = AwgnChannel::new(SEED, 1.0).unwrap();
    assert_eq!(channel.process(&zeros, &mut output).unwrap(), count);
    output
}

#[test]
fn pinned_corpus_covariance_and_lagged_correlations_stay_inside_bounds() {
    let samples = seeded_noise(CORPUS);
    assert_eq!(samples[0].re.to_bits(), 0x3f81_61ae);
    assert_eq!(samples[0].im.to_bits(), 0x3e01_1a4b);
    let (left, right) = components(&samples);
    assert!(pair_is_independent(&left, &right));
    if !streams_are_independent(&left, &right) {
        panic!(
            "smallest dependent prefix {:?}",
            smallest_dependent_prefix(&left, &right)
        );
    }
}

fn smallest_dependent_prefix(left: &[f64], right: &[f64]) -> Option<usize> {
    (2..=left.len()).find(|&count| !streams_are_independent(&left[..count], &right[..count]))
}

#[test]
fn copied_quadrature_stream_triggers_independence_check() {
    let samples = seeded_noise(CORPUS);
    let (left, _) = components(&samples);
    let copied = left.clone();
    assert_eq!(correlation(&left, &copied), 1.0);
    assert!(!streams_are_independent(&left, &copied));
    assert_eq!(smallest_dependent_prefix(&left, &copied), Some(25));
}
