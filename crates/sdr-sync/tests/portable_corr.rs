use sdr_dsp::Iq32;
use sdr_sync::correlate::{score, score_scalar};

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

fn energy(samples: &[Iq32]) -> f64 {
    samples.iter().fold(0.0, |sum, sample| {
        sum + f64::from(sample.re).powi(2) + f64::from(sample.im).powi(2)
    })
}

fn pairwise_sum(values: &[f64]) -> f64 {
    match values.len() {
        0 => 0.0,
        1 => values[0],
        n => pairwise_sum(&values[..n / 2]) + pairwise_sum(&values[n / 2..]),
    }
}

fn independent_score(reference: &[Iq32], samples: &[Iq32], reference_energy: f64) -> f64 {
    let mut real = Vec::with_capacity(reference.len());
    let mut imag = Vec::with_capacity(reference.len());
    let mut sample_energy = Vec::with_capacity(reference.len());
    for (&tap, &sample) in reference.iter().zip(samples) {
        let (a, b) = (f64::from(tap.re), f64::from(tap.im));
        let (x, y) = (f64::from(sample.re), f64::from(sample.im));
        real.push(a * x + b * y);
        imag.push(a * y - b * x);
        sample_energy.push(x * x + y * y);
    }
    let energy = pairwise_sum(&sample_energy);
    if energy == 0.0 {
        return 0.0;
    }
    let magnitude = pairwise_sum(&real).hypot(pairwise_sum(&imag));
    (magnitude / (reference_energy * energy).sqrt()).min(1.0)
}

#[test]
fn independent_score_is_one_for_a_matched_unit_pair() {
    let pair = [iq(1.0, 0.0), iq(0.0, 1.0)];
    assert_eq!(independent_score(&pair, &pair, energy(&pair)), 1.0);
}

fn kernels_match(reference: &[Iq32], samples: &[Iq32]) -> bool {
    let n = reference.len().min(samples.len());
    let taps = &reference[..n];
    let window = &samples[..n];
    let tap_energy = energy(taps);
    let expected = independent_score(taps, window, tap_energy);
    expected.is_finite()
        && score_scalar(taps, window, tap_energy) == expected
        && score(taps, window, tap_energy) == expected
}

fn assert_kernel_parity(reference: &[Iq32], samples: &[Iq32]) {
    if kernels_match(reference, samples) {
        return;
    }
    let max = reference.len().min(samples.len());
    for n in 1..=max {
        if !kernels_match(&reference[..n], &samples[..n]) {
            let taps = &reference[..n];
            let window = &samples[..n];
            let tap_energy = energy(taps);
            panic!(
                "smallest mismatch length {n}: independent {} scalar {} vector {}",
                independent_score(taps, window, tap_energy),
                score_scalar(taps, window, tap_energy),
                score(taps, window, tap_energy)
            );
        }
    }
    panic!("kernel parity failed without a shorter prefix");
}

#[test]
fn kernels_match_the_independent_score_on_a_unit_window() {
    let pair = [iq(1.0, 0.0), iq(0.0, 1.0)];
    assert_kernel_parity(&pair, &pair);
}

#[test]
fn kernels_match_on_nearly_cancelling_complex_products() {
    let scale = 16_777_216.0_f32;
    let cancelled_ref = [
        iq(scale, 0.0),
        iq(0.0, scale),
        iq(scale, 0.0),
        iq(0.0, scale),
    ];
    let cancelled = [
        iq(scale, 0.0),
        iq(0.0, scale),
        iq(-scale, 0.0),
        iq(0.0, -scale),
    ];
    assert_eq!(
        independent_score(&cancelled_ref, &cancelled, energy(&cancelled_ref)),
        0.0
    );
    assert_kernel_parity(&cancelled_ref, &cancelled);

    let nearly_ref = [
        iq(scale, 0.0),
        iq(scale, 0.0),
        iq(scale, 0.0),
        iq(scale, 0.0),
        iq(1.0, -1.0),
    ];
    let nearly = [
        iq(scale, 0.0),
        iq(-scale, 0.0),
        iq(scale, 0.0),
        iq(-scale + 2.0, 0.0),
        iq(1.0, 1.0),
    ];
    assert_kernel_parity(&nearly_ref, &nearly);
}

#[test]
fn kernels_match_on_very_small_complex_products() {
    let tiny = f32::from_bits(1);
    let subnormal = [
        iq(tiny, 0.0),
        iq(0.0, tiny),
        iq(-tiny, tiny),
        iq(tiny, -tiny),
    ];
    assert_eq!(
        independent_score(&subnormal, &subnormal, energy(&subnormal)),
        1.0
    );
    assert_kernel_parity(&subnormal, &subnormal);

    let normal = f32::MIN_POSITIVE;
    let small = [
        iq(normal, -normal),
        iq(-normal, normal),
        iq(normal, normal),
        iq(-normal, -normal),
        iq(normal, 0.0),
    ];
    let rotated = [
        iq(normal, normal),
        iq(-normal, -normal),
        iq(-normal, normal),
        iq(normal, -normal),
        iq(0.0, normal),
    ];
    assert_kernel_parity(&small, &small);
    assert_kernel_parity(&small, &rotated);
}

#[test]
fn representable_extreme_references_keep_finite_scores() {
    for magnitude in [f32::MAX, f32::MIN_POSITIVE, f32::from_bits(1)] {
        let reference = [
            iq(magnitude, 0.0),
            iq(0.0, magnitude),
            iq(-magnitude, 0.0),
            iq(0.0, -magnitude),
        ];
        let tap_energy = energy(&reference);
        assert!(tap_energy.is_finite() && tap_energy > 0.0);
        for value in [
            independent_score(&reference, &reference, tap_energy),
            score_scalar(&reference, &reference, tap_energy),
            score(&reference, &reference, tap_energy),
        ] {
            assert!(value.is_finite(), "magnitude {magnitude:?} score {value:?}");
            assert_eq!(value, 1.0);
        }
        assert_kernel_parity(&reference, &reference);
    }
}
