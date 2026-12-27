use sdr_dsp::{Decimator, DspBlock, Iq32};
use std::hint::black_box;
use std::time::Instant;

/// Convolves every input (newest tap first, zero history), then keeps 0, D, 2D.
fn direct(input: &[Iq32], taps: &[f32], factor: usize) -> Vec<Iq32> {
    let full: Vec<Iq32> = (0..input.len())
        .map(|index| {
            let mut sum = Iq32::default();
            for (&tap, sample) in taps.iter().zip(input[..=index].iter().rev()) {
                sum.re += tap * sample.re;
                sum.im += tap * sample.im;
            }
            sum
        })
        .collect();
    // Materialized so optimized builds cannot drop the discarded convolutions.
    black_box(full).into_iter().step_by(factor).collect()
}

fn decimate(decimator: &mut Decimator, chunks: &[&[Iq32]]) -> Vec<Iq32> {
    let mut retained = Vec::new();
    for chunk in chunks {
        let mut output = vec![Iq32::default(); decimator.output_len(chunk.len())];
        assert_eq!(decimator.process(chunk, &mut output), Ok(output.len()));
        retained.extend(output);
    }
    retained
}

#[test]
fn keeps_phase_zero_and_tap_order_across_chunks() {
    let taps = [1.0, 2.0, 4.0];
    let input = [1.0, 2.0, 3.0, 4.0, 5.0].map(|re| Iq32 { re, im: 0.0 });
    // y2 = 3 + 2*2 + 4*1, y4 = 5 + 2*4 + 4*3.
    let expected = [1.0, 11.0, 25.0].map(|re| Iq32 { re, im: 0.0 });
    assert_eq!(direct(&input, &taps, 2), expected);
    let (head, tail) = input.split_at(1);
    for chunks in [&[&input[..]][..], &[head, tail][..]] {
        let mut decimator = Decimator::new(&taps, 2).unwrap();
        assert_eq!(decimator.output_len(input.len()), 3);
        assert_eq!(decimate(&mut decimator, chunks), expected);
    }
}

/// Integer-valued samples and taps keep every f32 sum exact.
fn workload() -> ([f32; 16], [Iq32; 64]) {
    let taps = std::array::from_fn(|index| (index % 7) as f32 - 3.0);
    let input = std::array::from_fn(|index| Iq32 {
        re: (index * 3 % 17) as f32 - 8.0,
        im: (index * 7 % 19) as f32 - 9.0,
    });
    (taps, input)
}

/// Models the multiply counts; the decimator exposes no counter.
#[test]
fn matches_direct_filtering_with_fewer_modeled_multiplies() {
    let (taps, input) = workload();
    for (factor, expected) in [(2, 512), (4, 256), (8, 128)] {
        let mut decimator = Decimator::new(&taps, factor).unwrap();
        let outputs = decimate(&mut decimator, &[&input]);
        assert_eq!(outputs, direct(&input, &taps, factor));
        let full = taps.len() * input.len();
        let polyphase = taps.len() * outputs.len();
        assert_eq!((full, polyphase), (1024, expected));
        println!("factor {factor}: modeled multiplies direct {full}, polyphase {polyphase}");
    }
}

const SAMPLES: usize = 101;
// Unoptimized rates are not meaningful, so debug runs stay short.
const PASSES: usize = if cfg!(debug_assertions) { 10 } else { 1000 };

/// Times `pass` repeatedly and returns the sorted input rates in Msample/s.
fn rates(inputs: usize, mut pass: impl FnMut()) -> [f64; SAMPLES] {
    let mut rates = std::array::from_fn(|_| {
        let start = Instant::now();
        (0..PASSES).for_each(|_| pass());
        (inputs * PASSES) as f64 / start.elapsed().as_secs_f64() / 1e6
    });
    rates.sort_by(f64::total_cmp);
    rates
}

/// Prints rates without asserting on them; setup stays outside the timed passes.
#[test]
fn reports_direct_and_polyphase_throughput() {
    let (taps, input) = workload();
    let (arch, os) = (std::env::consts::ARCH, std::env::consts::OS);
    let debug = cfg!(debug_assertions);
    println!("target {arch}-{os}, debug assertions {debug}");
    println!(
        "{SAMPLES} samples of {PASSES} passes over {} inputs",
        input.len()
    );
    for factor in [2, 4, 8] {
        let mut decimator = Decimator::new(&taps, factor).unwrap();
        let mut output = vec![Iq32::default(); decimator.output_len(input.len())];
        let polyphase = rates(input.len(), || {
            let written = decimator.process(black_box(&input), &mut output);
            black_box((written.unwrap(), &output));
        });
        let full = rates(input.len(), || {
            black_box(direct(black_box(&input), &taps, factor));
        });
        for (name, r) in [("polyphase", polyphase), ("direct", full)] {
            let (min, median, max) = (r[0], r[SAMPLES / 2], r[SAMPLES - 1]);
            println!(
                "factor {factor} {name}: min {min:.1} median {median:.1} max {max:.1} Msample/s"
            );
        }
    }
}
