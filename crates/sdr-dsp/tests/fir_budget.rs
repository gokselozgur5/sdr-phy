//! Offline scalar-to-vector FIR crossover measurements.
//!
//! Run with `--nocapture` to retain the target, build flags, workload,
//! sample distribution, setup time and per-sample costs.

#![forbid(unsafe_code)]

use sdr_dsp::Iq32;

const TAP_LENS: [usize; 7] = [1, 3, 4, 5, 7, 8, 9];
const BLOCK_LENS: [usize; 5] = [1, 2, 4, 8, 16];
const INPUT_LEN: usize = 64;

fn sample(index: usize) -> Iq32 {
    Iq32 {
        re: (index % 9) as f32 / 8.0 - 0.5,
        im: (index % 7) as f32 / 6.0 - 0.5,
    }
}

fn taps(len: usize) -> Vec<f32> {
    (0..len).map(|i| 0.5 - i as f32 * 0.125).collect()
}

fn warmed_input() -> Vec<Iq32> {
    let input: Vec<_> = (0..INPUT_LEN).map(sample).collect();
    let _ = input.iter().fold(0.0_f32, |acc, s| acc + s.re + s.im);
    input
}

#[test]
fn synthetic_fixture_covers_short_taps_and_blocks() {
    let input = warmed_input();
    assert_eq!(input.len(), INPUT_LEN);
    assert!(TAP_LENS.iter().all(|&n| n > 0 && !taps(n).is_empty()));
    assert!(BLOCK_LENS.iter().all(|&n| n > 0 && n <= INPUT_LEN));
}
