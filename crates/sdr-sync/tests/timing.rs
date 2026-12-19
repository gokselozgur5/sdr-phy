#![forbid(unsafe_code)]

use std::f64::consts::{PI, TAU};

const SEED: u64 = 0x5344_525F_5048_5931;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        // SplitMix64 with independent initial states for data and noise.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        bits ^ (bits >> 31)
    }

    fn uniform(&mut self) -> f64 {
        // Midpoints of 2^52 equal intervals exclude both endpoints.
        ((self.next() >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
    }

    fn gaussian_pair(&mut self) -> (f64, f64) {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let (sin, cos) = (TAU * self.uniform()).sin_cos();
        (radius * cos, radius * sin)
    }
}

fn raised_cosine(t: f64) -> f64 {
    const ROLLOFF: f64 = 0.35;
    let twice_rolloff_time = 2.0 * ROLLOFF * t;
    if t == 0.0 {
        1.0
    } else if (twice_rolloff_time.abs() - 1.0).abs() < 1e-12 {
        ROLLOFF * (PI / (2.0 * ROLLOFF)).sin() / 2.0
    } else {
        (PI * t).sin() / (PI * t) * (PI * ROLLOFF * t).cos() / (1.0 - twice_rolloff_time.powi(2))
    }
}

#[test]
fn matched_pulse_handles_center_nyquist_zeros_and_singularities() {
    assert_eq!(raised_cosine(0.0), 1.0);
    assert!(raised_cosine(1.0).abs() < 1e-14);
    let t = 1.0 / 0.7;
    assert!((raised_cosine(-t) - raised_cosine(t + 1e-7)).abs() < 1e-7);
    assert!(Random(SEED).gaussian_pair().0.is_finite());
}

fn clock_time(index: f64, samples_per_symbol: usize, ppm: i32) -> f64 {
    // Input index 1 is the nominal first interpolation point for both loops.
    0.45 + (index - 1.0) / (samples_per_symbol as f64 * (1.0 + f64::from(ppm) * 1e-6))
}

#[test]
fn sample_clock_starts_late_and_preserves_drift_direction() {
    assert_eq!(clock_time(1.0, 2, 200), 0.45);
    assert!(clock_time(201.0, 2, 200) < 100.45);
    assert!(clock_time(201.0, 2, -200) > 100.45);
}
