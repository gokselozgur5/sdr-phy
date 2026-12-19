#![forbid(unsafe_code)]

const TARGET_BER: f64 = 1e-4;

fn gaussian_tail(x: f64) -> f64 {
    // Integrate the standard normal density by the midpoint rule. The
    // omitted tail beyond x + 10 is negligible for nonnegative x.
    let step = 10.0 / 1024.0;
    let sum: f64 = (0..1024)
        .map(|i| {
            let z = x + (f64::from(i) + 0.5) * step;
            (-0.5 * z * z).exp()
        })
        .sum();
    sum * step / std::f64::consts::TAU.sqrt()
}

fn theory_crossing(scale: f64, weight: f64, mut low: f64, mut high: f64) -> f64 {
    // The documented coherent AWGN baselines are weight * Q(sqrt(scale * Eb/N0)).
    for _ in 0..40 {
        let mid = (low + high) * 0.5;
        if weight * gaussian_tail((scale * 10.0_f64.powf(mid / 10.0)).sqrt()) > TARGET_BER {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) * 0.5
}

#[test]
fn coherent_awgn_reference_matches_tabulated_values() {
    assert!((gaussian_tail(0.0) - 0.5).abs() < 1e-12);
    assert!((gaussian_tail(3.0) - 0.001_349_898).abs() < 1e-7);
    assert!((theory_crossing(2.0, 1.0, 0.0, 10.0) - 8.40).abs() < 0.01);
    assert!((theory_crossing(0.8, 0.75, 4.0, 14.0) - 12.20).abs() < 0.02);
}
