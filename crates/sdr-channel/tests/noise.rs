use sdr_channel::noise::AwgnChannel;
use sdr_dsp::{DspBlock, Iq32};

const SEED: u64 = 0x5344_525F_5048_5931;
const CORPUS: usize = 16_384;

fn moments(samples: &[Iq32]) -> (f64, f64, f64, f64) {
    let n = samples.len() as f64;
    let (mut sum_i, mut sum_q, mut sq_i, mut sq_q) = (0.0, 0.0, 0.0, 0.0);
    for sample in samples {
        let i = f64::from(sample.re);
        let q = f64::from(sample.im);
        sum_i += i;
        sum_q += q;
        sq_i += i * i;
        sq_q += q * q;
    }
    let mean_i = sum_i / n;
    let mean_q = sum_q / n;
    (
        mean_i,
        mean_q,
        sq_i / n - mean_i * mean_i,
        sq_q / n - mean_q * mean_q,
    )
}

#[test]
fn corpus_mean_and_component_variances_match_noise_power() {
    let zeros = vec![Iq32::default(); CORPUS];
    for power in [0.25_f32, 1.0, 4.0] {
        let mut channel = AwgnChannel::new(SEED, power).unwrap();
        let mut output = vec![Iq32::default(); CORPUS];
        assert_eq!(channel.process(&zeros, &mut output).unwrap(), CORPUS);
        let (mean_i, mean_q, var_i, var_q) = moments(&output);
        let expected = 0.5 * f64::from(power);
        assert!(mean_i.abs() < 0.05, "power {power} mean I {mean_i}");
        assert!(mean_q.abs() < 0.05, "power {power} mean Q {mean_q}");
        assert!(
            (var_i - expected).abs() < 0.05,
            "power {power} var I {var_i}"
        );
        assert!(
            (var_q - expected).abs() < 0.05,
            "power {power} var Q {var_q}"
        );
    }
}
