#![forbid(unsafe_code)]

use std::f64::consts::TAU;

const SEED: u64 = 0x5344_525F_5048_5931;

// SplitMix64 and Box-Muller, independent of the modem and codec.
struct Samples(u64);

impl Samples {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        bits ^ (bits >> 31)
    }

    fn uniform(&mut self) -> f64 {
        ((self.next() >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
    }

    fn normal_pair(&mut self) -> [f64; 2] {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let (sin, cos) = (TAU * self.uniform()).sin_cos();
        [radius * cos, radius * sin]
    }
}

#[test]
fn channel_samples_are_reproducible_and_finite() {
    let mut first = Samples(SEED);
    let mut second = Samples(SEED);
    for _ in 0..32 {
        assert_eq!(first.next(), second.next());
        let uniform = first.uniform();
        assert!((0.0..1.0).contains(&uniform) && uniform > 0.0);
        assert_eq!(uniform, second.uniform());
        let pair = first.normal_pair();
        assert!(pair.into_iter().all(f64::is_finite));
        assert_eq!(pair, second.normal_pair());
    }
}
