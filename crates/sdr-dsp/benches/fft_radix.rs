//! Offline radix-four against radix-two FFT bench.
//!
//! Run `cargo test -p sdr-dsp --benches --release -- --nocapture`.

use sdr_dsp::{DspBlock, Fft, Iq32};
use std::f64::consts::TAU;

fn sample(i: usize) -> Iq32 {
    Iq32 {
        re: (i % 9) as f32 / 8.0 - 0.5,
        im: (i % 7) as f32 / 6.0 - 0.5,
    }
}

/// The forward radix-two transform that `Fft` used before radix-four.
fn radix_two(input: &[Iq32], output: &mut [Iq32]) {
    output.copy_from_slice(input);
    let len = output.len();
    let bits = len.trailing_zeros();
    for index in 0..len {
        let swapped = index.reverse_bits() >> (usize::BITS - bits);
        if index < swapped {
            output.swap(index, swapped);
        }
    }
    let mut width = 2;
    while width <= len {
        let (half, step) = (width / 2, -TAU / width as f64);
        for start in (0..len).step_by(width) {
            for offset in 0..half {
                let (sin, cos) = (step * offset as f64).sin_cos();
                let (re, im) = (cos as f32, sin as f32);
                let even = output[start + offset];
                let odd = output[start + offset + half] * Iq32 { re, im };
                output[start + offset] = even + odd;
                output[start + offset + half] = Iq32 {
                    re: even.re - odd.re,
                    im: even.im - odd.im,
                };
            }
        }
        width *= 2;
    }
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

#[test]
fn transforms_agree_on_every_benched_length() {
    for len in [16usize, 64, 1024, 8, 32, 512] {
        let input: Vec<_> = (0..len).map(sample).collect();
        let mut fast = vec![Iq32::default(); len];
        let mut reference = fast.clone();
        let mut fft = Fft::new(len).unwrap();
        fft.process(&input, &mut fast).unwrap();
        radix_two(&input, &mut reference);
        for (a, b) in fast.iter().zip(&reference) {
            let error = (a.re - b.re).abs().max((a.im - b.im).abs());
            assert!(error < 1e-3, "len {len}: {a:?} != {b:?}");
        }
    }
}
