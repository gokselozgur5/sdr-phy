use sdr_dsp::{Iq32, PhyError, PowerSum};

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

#[test]
fn silence_is_zero_and_nonfinite_keeps_the_prefix() {
    let mut sum = PowerSum::new();
    sum.accumulate(&[Iq32::default(); 64]).expect("silence");
    assert_eq!(sum.total(), 0.0);
    assert_eq!(sum.len(), 64);

    sum.reset();
    let prefix = Iq32 { re: 3.0, im: 4.0 };
    let bad = Iq32 {
        re: f32::NAN,
        im: 0.0,
    };
    assert_eq!(
        sum.accumulate(&[prefix, bad, prefix]),
        Err(PhyError::InvalidParameter("sample"))
    );
    assert_eq!(sum.total(), 25.0);
    assert_eq!(sum.len(), 1);

    let inf = Iq32 {
        re: f32::INFINITY,
        im: 1.0,
    };
    assert_eq!(
        sum.accumulate(&[inf]),
        Err(PhyError::InvalidParameter("sample"))
    );
    assert_eq!(sum.total(), 25.0);
    assert_eq!(sum.len(), 1);
}
