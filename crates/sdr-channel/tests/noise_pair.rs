const SIGMAS: f64 = 5.0;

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
