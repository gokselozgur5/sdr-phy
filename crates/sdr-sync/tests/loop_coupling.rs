//! Joint timing and carrier acquisition through a mid-stream amplitude step.

#![forbid(unsafe_code)]

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

use sdr_dsp::Iq32;

const SEED: u64 = 0x5344_525F_5048_5931;
const SYMBOLS: usize = 4096;
const PULSE_SPAN: usize = 12;

// SplitMix64 and Box-Muller, as in the timing fixture.
struct Random(u64);

impl Random {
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

    fn gaussian_pair(&mut self) -> (f64, f64) {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let (sin, cos) = (TAU * self.uniform()).sin_cos();
        (radius * cos, radius * sin)
    }
}

fn raised_cosine(t: f64) -> f64 {
    const ROLLOFF: f64 = 0.35;
    let edge = 2.0 * ROLLOFF * t;
    if t == 0.0 {
        1.0
    } else if (edge.abs() - 1.0).abs() < 1e-12 {
        ROLLOFF * (PI / (2.0 * ROLLOFF)).sin() / 2.0
    } else {
        (PI * t).sin() / (PI * t) * (PI * ROLLOFF * t).cos() / (1.0 - edge.powi(2))
    }
}

// Symbol time of an input sample. The receiver samples at two per symbol.
fn clock_time(sample: f64, ppm: f64) -> f64 {
    0.45 + (sample - 1.0) / (2.0 * (1.0 + ppm * 1e-6))
}

#[derive(Clone, Copy)]
struct Impairment {
    ppm: f64,
    cycles_per_symbol: f64,
}

fn labels() -> Vec<(f64, f64)> {
    let mut data = Random(SEED);
    let mut sign = || FRAC_1_SQRT_2.copysign(if data.next() >> 63 == 0 { -1.0 } else { 1.0 });
    (0..SYMBOLS + 2 * PULSE_SPAN)
        .map(|_| (sign(), sign()))
        .collect()
}
