use sdr_dsp::{DspBlock, Fft, Iq32};

const TOLERANCE: f64 = 1e-4;

fn energy(samples: &[Iq32]) -> f64 {
    samples
        .iter()
        .map(|s| f64::from(s.re).powi(2) + f64::from(s.im).powi(2))
        .sum()
}

fn assert_close(actual: f64, expected: f64, what: &str, len: usize) {
    assert!(
        (actual - expected).abs() <= TOLERANCE * expected.abs(),
        "len {len}, {what}: {actual} vs {expected}"
    );
}

fn run(mut fft: Fft, input: &[Iq32]) -> Vec<Iq32> {
    let mut output = vec![Iq32::default(); input.len()];
    assert_eq!(fft.process(input, &mut output), Ok(input.len()));
    output
}

/// Checks both Parseval identities and the DC bin against direct input sums.
fn check_identities(input: &[Iq32]) {
    let len = input.len();
    let bins = run(Fft::new(len).unwrap(), input);
    let back = run(Fft::inverse(len).unwrap(), &bins);
    let n = len as f64;
    assert_close(energy(&bins), n * energy(input), "forward energy", len);
    assert_close(n * energy(&back), energy(&bins), "inverse energy", len);
    let dc_re: f64 = input.iter().map(|s| f64::from(s.re)).sum();
    let dc_im: f64 = input.iter().map(|s| f64::from(s.im)).sum();
    assert_close(f64::from(bins[0].re), dc_re, "DC real", len);
    assert_close(f64::from(bins[0].im), dc_im, "DC imaginary", len);
}

#[test]
fn smallest_unequal_input_pins_scale_and_part_order() {
    let input = [Iq32 { re: 1.0, im: 0.0 }, Iq32 { re: 0.0, im: 2.0 }];
    let bins = run(Fft::new(2).unwrap(), &input);
    assert_eq!(
        bins,
        [Iq32 { re: 1.0, im: 2.0 }, Iq32 { re: 1.0, im: -2.0 }]
    );
    assert_eq!(energy(&bins), 10.0);
    assert_eq!(run(Fft::inverse(2).unwrap(), &bins), input);
    check_identities(&input);
}

/// Fixed-seed linear congruential generator with values in `[-1, 1)`.
fn next_unit(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 16) as f32 / 32_768.0 - 1.0
}

#[test]
fn seeded_complex_input_satisfies_identities_at_mixed_radix_lengths() {
    let mut state = 0x5EED_0129;
    for len in [1, 2, 4, 8, 16, 32, 64, 128] {
        let input: Vec<_> = (0..len)
            .map(|_| Iq32 {
                re: next_unit(&mut state),
                im: 3.0 * next_unit(&mut state),
            })
            .collect();
        check_identities(&input);
    }
}

#[test]
fn all_zero_block_keeps_both_energies_at_zero() {
    for len in [1, 2, 4, 8, 16, 32, 64, 128] {
        check_identities(&vec![Iq32::default(); len]);
    }
}
