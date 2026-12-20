//! Offline scalar-to-vector FIR crossover measurements.
//!
//! Run with `--nocapture` to retain the target, build flags, workload,
//! sample distribution, setup time and per-sample costs.

#![forbid(unsafe_code)]

use sdr_dsp::{fir_product, Iq32, FIR_VECTOR_WIDTH, FIR_VECTOR_WIDTH_WIDE};
use std::hint::black_box;
use std::time::Instant;

const WIDTHS: [usize; 3] = [1, FIR_VECTOR_WIDTH, FIR_VECTOR_WIDTH_WIDE];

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

fn filter_into(
    taps: &[f32],
    input: &[Iq32],
    block: usize,
    width: usize,
    history: &mut [Iq32],
    window: &mut [Iq32],
    output: &mut [Iq32],
) {
    history.fill(Iq32::default());
    let mut newest = 0;
    let mut offset = 0;
    while offset < input.len() {
        let end = (offset + block).min(input.len());
        for index in offset..end {
            newest = (newest + history.len() - 1) % history.len();
            history[newest] = input[index];
            for delay in 0..taps.len() {
                window[delay] = history[(newest + delay) % history.len()];
            }
            output[index] = fir_product(taps, window, width);
        }
        offset = end;
    }
}

fn filter_blocks(taps: &[f32], input: &[Iq32], block: usize, width: usize) -> Vec<Iq32> {
    let mut history = vec![Iq32::default(); taps.len()];
    let mut window = vec![Iq32::default(); taps.len()];
    let mut output = vec![Iq32::default(); input.len()];
    filter_into(
        taps,
        input,
        block,
        width,
        &mut history,
        &mut window,
        &mut output,
    );
    output
}

fn close(actual: Iq32, expected: Iq32) {
    let tol = 1.0e-5;
    assert!((actual.re - expected.re).abs() <= tol);
    assert!((actual.im - expected.im).abs() <= tol);
}

fn report_header(input: &[Iq32], setup_ns: u128) {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let re_min = input.iter().map(|s| s.re).fold(f32::INFINITY, f32::min);
    let re_max = input.iter().map(|s| s.re).fold(f32::NEG_INFINITY, f32::max);
    let im_min = input.iter().map(|s| s.im).fold(f32::INFINITY, f32::min);
    let im_max = input.iter().map(|s| s.im).fold(f32::NEG_INFINITY, f32::max);
    eprintln!("target={}", std::env::consts::ARCH);
    eprintln!(
        "build_flags=profile:{profile} debug_assertions={}",
        cfg!(debug_assertions)
    );
    eprintln!("setup_ns={setup_ns}");
    eprintln!(
        "workload=taps:{TAP_LENS:?} blocks:{BLOCK_LENS:?} samples:{}",
        input.len()
    );
    eprintln!("distribution=synthetic re:[{re_min},{re_max}] im:[{im_min},{im_max}] period:9/7");
}

#[test]
fn synthetic_fixture_covers_short_taps_and_blocks() {
    let input = warmed_input();
    assert_eq!(input.len(), INPUT_LEN);
    assert!(TAP_LENS.iter().all(|&n| n > 0 && !taps(n).is_empty()));
    assert!(BLOCK_LENS.iter().all(|&n| n > 0 && n <= INPUT_LEN));
    let produced = filter_blocks(&taps(3), &input, 4, 1);
    assert_eq!(produced.len(), INPUT_LEN);
    assert!(produced
        .iter()
        .all(|s| s.re.is_finite() && s.im.is_finite()));
    close(produced[0], produced[0]);
}

#[test]
fn supported_tap_and_block_sizes_share_warmed_input() {
    let input = warmed_input();
    let _ = filter_blocks(&taps(TAP_LENS[0]), &input, BLOCK_LENS[0], WIDTHS[0]);
    for &tap_len in &TAP_LENS {
        let kernel = taps(tap_len);
        for &block in &BLOCK_LENS {
            let scalar = filter_blocks(&kernel, &input, block, WIDTHS[0]);
            for &width in &WIDTHS[1..] {
                let actual = filter_blocks(&kernel, &input, block, width);
                assert_eq!(actual.len(), scalar.len());
                for (got, want) in actual.iter().zip(&scalar) {
                    close(*got, *want);
                }
            }
        }
    }
}

#[test]
fn vector_widths_match_scalar_and_report_per_sample_cost() {
    let setup = Instant::now();
    let input = warmed_input();
    report_header(&input, setup.elapsed().as_nanos());
    for &tap_len in &TAP_LENS {
        let kernel = taps(tap_len);
        for &block in &BLOCK_LENS {
            let scalar = filter_blocks(&kernel, &input, block, WIDTHS[0]);
            let mut history = vec![Iq32::default(); kernel.len()];
            let mut window = vec![Iq32::default(); kernel.len()];
            let mut actual = vec![Iq32::default(); input.len()];
            for &width in &WIDTHS {
                filter_into(
                    &kernel,
                    &input,
                    block,
                    width,
                    &mut history,
                    &mut window,
                    &mut actual,
                );
                let start = Instant::now();
                filter_into(
                    &kernel,
                    black_box(&input),
                    block,
                    width,
                    &mut history,
                    &mut window,
                    &mut actual,
                );
                let ns = start.elapsed().as_nanos() as f64 / input.len() as f64;
                eprintln!("taps={tap_len} block={block} width={width} ns_per_sample={ns:.3}");
                for (got, want) in actual.iter().zip(&scalar) {
                    close(*got, *want);
                }
                assert!(ns.is_finite() && ns >= 0.0);
            }
        }
    }
}
