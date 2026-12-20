use sdr_dsp::{Iq32, PowerSum};

fn reference_power(samples: &[Iq32]) -> f64 {
    samples
        .iter()
        .map(|sample| {
            let re = f64::from(sample.re);
            let im = f64::from(sample.im);
            re * re + im * im
        })
        .sum()
}

#[test]
fn alternating_high_low_matches_f64_reference() {
    let high = Iq32 {
        re: 1_048_576.0,
        im: 0.0,
    };
    let low = Iq32 { re: 1.0, im: 1.0 };
    let samples: Vec<Iq32> = (0..8192)
        .map(|index| if index % 2 == 0 { high } else { low })
        .collect();

    let mut sum = PowerSum::new();
    sum.accumulate(&samples).expect("finite samples");

    let expected = reference_power(&samples);
    let naive_f32: f32 = samples.iter().map(|sample| sample.norm_sqr()).sum();
    assert_ne!(f64::from(naive_f32), expected);
    assert!((sum.total() - expected).abs() <= expected * 1.0e-12);
    assert_eq!(sum.len(), samples.len());
}
