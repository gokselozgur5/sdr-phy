//! Offline decimator bench: time per emitted decimated sample.
//!
//! Run `cargo test -p sdr-dsp --bench decimate --release -- --nocapture`.

use sdr_dsp::{Decimator, DspBlock, Iq32, PhyError};
use std::hint::black_box;
use std::time::Instant;

const TAPS: usize = 16;
const INPUTS: usize = 4096;
const FACTORS: [usize; 3] = [2, 4, 8];
const PASSES: usize = 7;

fn sample(i: usize) -> Iq32 {
    Iq32 {
        re: (i % 9) as f32 / 8.0 - 0.5,
        im: (i % 7) as f32 / 6.0 - 0.5,
    }
}

fn workload() -> ([f32; TAPS], Vec<Iq32>) {
    let taps = std::array::from_fn(|i| 0.5 - i as f32 * 0.03125);
    (taps, (0..INPUTS).map(sample).collect())
}

fn pass(decimator: &mut Decimator, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
    let written = decimator.process(black_box(input), output);
    black_box(output);
    written
}

#[test]
fn bench_fixture_emits_one_output_per_factor_inputs() {
    let (taps, input) = workload();
    for factor in FACTORS {
        let mut decimator = Decimator::new(&taps, factor).unwrap();
        let mut output = vec![Iq32::default(); INPUTS / factor];
        let written = pass(&mut decimator, &input, &mut output);
        assert_eq!(written, Ok(INPUTS / factor), "factor {factor}");
    }
}

#[test]
fn report_time_per_emitted_sample() {
    let setup = Instant::now();
    let (taps, input) = workload();
    println!(
        "target={} setup_ns={}",
        std::env::consts::ARCH,
        setup.elapsed().as_nanos()
    );
    println!("build_flags=debug_assertions:{}", cfg!(debug_assertions));
    println!("distribution=synthetic period:9/7 workload={INPUTS} taps={TAPS}");
    for factor in FACTORS {
        let mut decimator = Decimator::new(&taps, factor).unwrap();
        let emitted = INPUTS / factor;
        let mut output = vec![Iq32::default(); emitted];
        pass(&mut decimator, &input, &mut output).unwrap();
        let fastest = (0..PASSES)
            .map(|_| {
                let start = Instant::now();
                pass(&mut decimator, &input, &mut output).unwrap();
                start.elapsed()
            })
            .min()
            .expect("at least one timed pass");
        let ns = fastest.as_nanos() as f64;
        println!(
            "factor={factor} ns_per_emitted_sample={:.3} ns_per_input={:.3}",
            ns / emitted as f64,
            ns / INPUTS as f64
        );
    }
}
