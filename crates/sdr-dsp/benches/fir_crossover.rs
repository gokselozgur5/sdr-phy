//! Offline FIR scalar-to-vector crossover bench.
//!
//! Run `cargo test -p sdr-dsp --benches --release -- --nocapture`.

use sdr_dsp::{fir_product, Iq32, FIR_VECTOR_WIDTH, FIR_VECTOR_WIDTH_WIDE};
use std::hint::black_box;
use std::time::Instant;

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

#[test]
fn report_short_block_crossover() {
    let setup = Instant::now();
    let input: Vec<_> = (0..64).map(sample).collect();
    println!(
        "target={} setup_ns={}",
        std::env::consts::ARCH,
        setup.elapsed().as_nanos()
    );
    println!("build_flags=debug_assertions:{}", cfg!(debug_assertions));
    println!("distribution=synthetic period:9/7 workload=64");
    for tap_len in [3usize, 5, 8, 9] {
        let taps: Vec<f32> = (0..tap_len).map(|i| 0.5 - i as f32 * 0.125).collect();
        for block in [1usize, 4, 16] {
            for &width in &WIDTHS {
                let mut hist = vec![Iq32::default(); tap_len];
                let mut window = hist.clone();
                let mut newest = 0;
                for chunk in input.chunks(block) {
                    for &x in chunk {
                        black_box(step(&taps, &mut hist, &mut window, &mut newest, x, width));
                    }
                }
                let start = Instant::now();
                for chunk in input.chunks(block) {
                    for &x in chunk {
                        black_box(step(&taps, &mut hist, &mut window, &mut newest, x, width));
                    }
                }
                let ns = start.elapsed().as_nanos() as f64 / input.len() as f64;
                println!("taps={tap_len} block={block} width={width} ns_per_sample={ns:.3}");
            }
        }
    }
}
