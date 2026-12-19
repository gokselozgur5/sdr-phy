use sdr_dsp::{Iq32, PhyError};
use sdr_mod::{ConstellationMapper, Psk, Qam16};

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

#[test]
fn qam_matches_exhaustive_likelihoods() {
    let levels = [(3.0, 0b00), (1.0, 0b01), (-1.0, 0b11), (-3.0, 0b10)];
    let mut points = [(0.0, 0.0, 0); 16];
    for (row, (i, i_bits)) in levels.into_iter().enumerate() {
        for (col, (q, q_bits)) in levels.into_iter().enumerate() {
            let scale = 10.0_f64.sqrt().recip();
            points[4 * row + col] = (i * scale, q * scale, (i_bits << 2) | q_bits);
        }
    }
    compare_exhaustive(&Qam16, &points);
}

#[test]
fn sign_and_magnitude_boundaries_follow_mapping_order() {
    let midpoint = 2.0 / 10.0_f32.sqrt();
    let samples = [
        Iq32 { re: 0.0, im: 0.0 },
        Iq32 {
            re: midpoint - 0.01,
            im: -midpoint + 0.01,
        },
        Iq32 {
            re: midpoint + 0.01,
            im: -midpoint - 0.01,
        },
    ];
    let mut output = [0.0; 12];
    assert_eq!(Qam16.demap_llr(&samples, 0.001, &mut output), Ok(12));
    assert_eq!([output[0], output[2]], [0.0, 0.0]);
    assert_eq!(
        <[f32; 4]>::try_from(&output[4..8])
            .unwrap()
            .map(|v| v > 0.0),
        [true, false, false, false]
    );
    assert_eq!(
        <[f32; 4]>::try_from(&output[8..12])
            .unwrap()
            .map(|v| v > 0.0),
        [true, true, false, true]
    );
}

#[test]
fn malformed_inputs_and_short_buffers_leave_output_untouched() {
    let sample = Iq32 { re: 1.0, im: 0.0 };
    let mappers: [&dyn ConstellationMapper; 3] = [&Psk::Bpsk, &Psk::Qpsk, &Qam16];
    for mapper in mappers {
        let mut output = [123.0; 8];
        for variance in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                mapper.demap_llr(&[sample], variance, &mut output),
                Err(PhyError::InvalidParameter("noise variance"))
            );
        }
        for invalid in [
            Iq32 {
                re: f32::NAN,
                ..sample
            },
            Iq32 {
                im: f32::INFINITY,
                ..sample
            },
        ] {
            assert_eq!(
                mapper.demap_llr(&[sample, invalid], 1.0, &mut output),
                Err(PhyError::InvalidParameter("symbols"))
            );
        }
        let required = 2 * mapper.bits_per_symbol();
        let provided = required - 1;
        assert_eq!(
            mapper.demap_llr(&[sample; 2], 1.0, &mut output[..provided]),
            Err(PhyError::BufferTooSmall { required, provided })
        );
        assert_eq!(mapper.demap_llr(&[], 1.0, &mut output), Ok(0));
        assert_eq!(output, [123.0; 8]);
        assert_eq!(
            mapper.demap_llr(&[sample; 2], 1.0, &mut output),
            Ok(required)
        );
        let (first, second) = output[..required].split_at(required / 2);
        assert_eq!(first, second);
        assert!(output[required..].iter().all(|&v| v == 123.0));
    }
}

#[test]
fn large_offsets_preserve_relative_likelihoods() {
    let mut output = [0.0; 4];
    let sample = Iq32 {
        re: 0.25,
        im: f32::MAX,
    };
    assert_eq!(Psk::Bpsk.demap_llr(&[sample], 0.5, &mut output), Ok(1));
    assert_eq!(output[0], 1.0);

    assert_eq!(Qam16.demap_llr(&[sample], 2.0, &mut output), Ok(4));
    let large_offset = output;
    assert_eq!(
        Qam16.demap_llr(&[Iq32 { im: 0.0, ..sample }], 2.0, &mut output),
        Ok(4)
    );
    assert_eq!(large_offset[..2], output[..2]);
    let expected = f64::from(f32::MAX) / 10.0_f64.sqrt();
    assert!((f64::from(large_offset[3]) / expected - 1.0).abs() < 1e-6);
}

#[test]
fn extreme_positive_variances_and_tiny_variances_are_supported() {
    let samples = [Iq32 { re: 0.0, im: 0.0 }];
    let mut output = [0.0; 4];
    assert_eq!(Qam16.demap_llr(&samples, f32::MAX, &mut output), Ok(4));
    assert_eq!([output[0], output[2]], [0.0, 0.0]);
    let expected = -0.4 / f64::from(f32::MAX);
    assert!((f64::from(output[1]) / expected - 1.0).abs() < 1e-5);

    let samples = [Iq32 { re: -1.0, im: 0.0 }];
    assert_eq!(
        Qam16.demap_llr(&samples, f32::from_bits(1), &mut output),
        Ok(4)
    );
    assert_eq!(
        output,
        [f32::NEG_INFINITY, f32::INFINITY, 0.0, f32::NEG_INFINITY]
    );
}
