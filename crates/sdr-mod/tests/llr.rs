use sdr_dsp::Iq32;
use sdr_mod::{ConstellationMapper, Psk};

fn compare_exhaustive(mapper: &impl ConstellationMapper, points: &[(f64, f64, usize)]) {
    let width = mapper.bits_per_symbol();
    for variance in [0.08_f32, 0.7] {
        for &(re, im, label) in points {
            let sample = Iq32 {
                re: re as f32 + 0.037,
                im: im as f32 - 0.061,
            };
            let mut output = [f32::NAN; 4];
            assert_eq!(
                mapper.demap_llr(&[sample], variance, &mut output),
                Ok(width)
            );
            for (bit, &actual) in output[..width].iter().enumerate() {
                let mut sums = [0.0; 2];
                for &(i, q, bits) in points {
                    let distance =
                        (f64::from(sample.re) - i).powi(2) + (f64::from(sample.im) - q).powi(2);
                    let value = (bits >> (width - bit - 1)) & 1;
                    sums[value] += (-distance / (2.0 * f64::from(variance))).exp();
                }
                let expected = (sums[0] / sums[1]).ln();
                assert!(
                    (f64::from(actual) - expected).abs() < 4e-6,
                    "{sample:?} bit {bit}: {actual} vs {expected}"
                );
                assert_eq!(actual < 0.0, expected < 0.0);
                if variance == 0.08 {
                    assert_eq!(usize::from(actual < 0.0), (label >> (width - bit - 1)) & 1);
                }
            }
            assert!(output[width..].iter().all(|value| value.is_nan()));
        }
    }
}

#[test]
fn psk_matches_exhaustive_likelihoods() {
    compare_exhaustive(&Psk::Bpsk, &[(1.0, 0.0, 0b0), (-1.0, 0.0, 0b1)]);
    let a = std::f64::consts::FRAC_1_SQRT_2;
    compare_exhaustive(
        &Psk::Qpsk,
        &[(a, a, 0b00), (a, -a, 0b01), (-a, a, 0b10), (-a, -a, 0b11)],
    );
}
