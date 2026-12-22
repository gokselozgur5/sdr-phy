use std::f64::consts::TAU;

use sdr_dsp::Iq32;
use sdr_viz::{SpectralAxis, Spectrum};

#[test]
fn signed_tones_have_the_expected_frequency_for_odd_and_even_lengths() {
    for len in [5, 8] {
        let axis = SpectralAxis::new(len, len as f64 * 100.0).unwrap();
        for sign in [-1.0, 1.0] {
            let samples: Vec<_> = (0..len)
                .map(|index| {
                    let (im, re) = (sign * TAU * index as f64 / len as f64).sin_cos();
                    Iq32 {
                        re: re as f32,
                        im: im as f32,
                    }
                })
                .collect();
            let peak_bin = if len == 8 {
                let mut spectrum = Spectrum::new(len, len).unwrap();
                let row = spectrum.rows(&samples).unwrap().remove(0);
                (0..len).max_by(|&a, &b| row[a].total_cmp(&row[b])).unwrap()
            } else {
                let power = |bin| {
                    let (re, im) =
                        samples
                            .iter()
                            .enumerate()
                            .fold((0.0, 0.0), |(re, im), (index, sample)| {
                                let (sin, cos) =
                                    (-TAU * bin as f64 * index as f64 / len as f64).sin_cos();
                                (
                                    re + sample.re as f64 * cos - sample.im as f64 * sin,
                                    im + sample.re as f64 * sin + sample.im as f64 * cos,
                                )
                            });
                    re * re + im * im
                };
                (0..len)
                    .max_by(|&a, &b| power(a).total_cmp(&power(b)))
                    .unwrap()
            };
            let (_, hz) = axis.bins().find(|&(bin, _)| bin == peak_bin).unwrap();
            assert!((hz - sign * 100.0).abs() < 1e-9);
        }
    }
}

#[test]
fn zoom_preserves_dc_and_the_full_sampled_bandwidth() {
    let axis = SpectralAxis::new(8, 800.0).unwrap();
    assert_eq!(axis.bins().nth(4), Some((0, 0.0)));
    assert_eq!(axis.bins().next(), Some((4, -400.0)));
    assert_eq!(
        axis.visible_bins(-100.0..=100.0).collect::<Vec<_>>(),
        [(7, -100.0), (0, 0.0), (1, 100.0)]
    );
    assert_eq!(axis.sampled_bandwidth_hz(), 800.0);
}

#[test]
fn inclusive_zoom_keeps_bins_at_exact_odd_length_boundaries() {
    let axis = SpectralAxis::new(25, 2500.0).unwrap();
    let bins: Vec<_> = axis.visible_bins(-700.0..=700.0).collect();
    assert_eq!(bins.len(), 15);
    assert_eq!(bins.first(), Some(&(18, -700.0)));
    assert_eq!(bins.last(), Some(&(7, 700.0)));
}

#[test]
fn frequency_scaling_handles_extreme_finite_sample_rates() {
    let highest_rate = SpectralAxis::new(8, f64::MAX).unwrap();
    assert_eq!(highest_rate.bins().next(), Some((4, -f64::MAX / 2.0)));

    let subnormal_rate = SpectralAxis::new(8, f64::from_bits(3)).unwrap();
    assert_eq!(subnormal_rate.bins().next(), Some((4, -f64::from_bits(2))));
}
