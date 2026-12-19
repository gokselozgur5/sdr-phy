use std::f64::consts::TAU;

// The matched cascade magnitude is the squared magnitude of one stage.
fn cascade_gain(taps: &[f32], cycles_per_sample: f64) -> f64 {
    let mut real = 0.0;
    let mut imaginary = 0.0;
    for (index, &tap) in taps.iter().enumerate() {
        let (sin, cos) = (-TAU * cycles_per_sample * index as f64).sin_cos();
        real += f64::from(tap) * cos;
        imaginary += f64::from(tap) * sin;
    }
    real * real + imaginary * imaginary
}

#[test]
fn complex_response_matches_two_tap_analytic_cascade() {
    // H(f) = 1 - exp(-i 2 pi f).
    let taps = [1.0, -1.0];
    for (frequency, expected) in [(0.0, 0.0), (0.25, 2.0), (0.5, 4.0)] {
        let actual = cascade_gain(&taps, frequency);
        assert!(
            (actual - expected).abs() < 1e-12,
            "frequency {frequency} cycles/sample: expected {expected}, got {actual}"
        );
    }
}
