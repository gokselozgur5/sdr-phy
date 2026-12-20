use sdr_dsp::Iq32;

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
