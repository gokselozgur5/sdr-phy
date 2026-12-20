//! Offline FIR scalar-to-vector crossover bench.
//!
//! Run `cargo test -p sdr-dsp --benches --release -- --nocapture`.

use sdr_dsp::{fir_product, Iq32, FIR_VECTOR_WIDTH, FIR_VECTOR_WIDTH_WIDE};

const WIDTHS: [usize; 3] = [1, FIR_VECTOR_WIDTH, FIR_VECTOR_WIDTH_WIDE];

fn sample(i: usize) -> Iq32 {
    Iq32 {
        re: (i % 9) as f32 / 8.0 - 0.5,
        im: (i % 7) as f32 / 6.0 - 0.5,
    }
}

fn step(
    taps: &[f32],
    hist: &mut [Iq32],
    window: &mut [Iq32],
    newest: &mut usize,
    x: Iq32,
    width: usize,
) -> Iq32 {
    *newest = (*newest + hist.len() - 1) % hist.len();
    hist[*newest] = x;
    for delay in 0..taps.len() {
        window[delay] = hist[(*newest + delay) % hist.len()];
    }
    fir_product(taps, window, width)
}

#[test]
fn bench_fixture_builds_a_finite_sample() {
    let taps = [0.5, 0.375, 0.25];
    let mut hist = [Iq32::default(); 3];
    let mut window = hist;
    for &width in &WIDTHS {
        let mut newest = 0;
        hist.fill(Iq32::default());
        let got = step(&taps, &mut hist, &mut window, &mut newest, sample(0), width);
        assert!(got.re.is_finite() && got.im.is_finite());
    }
}
