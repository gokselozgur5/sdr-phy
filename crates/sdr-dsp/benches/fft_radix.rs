//! Offline radix-four against radix-two FFT bench.
//!
//! Run `cargo test -p sdr-dsp --benches --release -- --nocapture`.

use sdr_dsp::{DspBlock, Fft, Iq32};
use std::f64::consts::TAU;

/// The forward radix-two transform that `Fft` used before radix-four.
fn radix_two(_input: &[Iq32], _output: &mut [Iq32]) {
    todo!("radix-two reference")
}

#[test]
fn impulse_at_one_matches_the_forward_exponential() {
    let mut input = [Iq32::default(); 8];
    input[1].re = 1.0;
    let (mut fast, mut reference) = (input, input);
    Fft::new(8).unwrap().process(&input, &mut fast).unwrap();
    radix_two(&input, &mut reference);
    for (k, (a, b)) in fast.iter().zip(&reference).enumerate() {
        let (sin, cos) = (TAU * k as f64 / 8.0).sin_cos();
        for got in [a, b] {
            assert!((got.re - cos as f32).abs() < 1e-5, "bin {k}: {got:?}");
            assert!((got.im + sin as f32).abs() < 1e-5, "bin {k}: {got:?}");
        }
    }
}
