use std::f64::consts::TAU;

use sdr_dsp::Iq32;
use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};
use sdr_sync::coarse::{estimate_coarse_frequency, radians_per_symbol, CoarseFrequencyError};

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

#[test]
fn recovers_signed_offsets_and_wraps_aliased_offsets() {
    let reference = [iq(1.0, 0.0), iq(0.0, 1.0), iq(-0.5, 0.0), iq(0.0, -0.5)];
    for (injected, expected) in [
        (0.03125, 0.03125),
        (-0.0625, -0.0625),
        (0.1249, 0.1249),
        (-0.1249, -0.1249),
        (0.1251, -0.1249),
        (-0.1251, 0.1249),
    ] {
        let received: Vec<_> = reference
            .iter()
            .cycle()
            .take(8)
            .enumerate()
            .map(|(index, sample)| {
                let (sin, cos) = (0.37 + TAU * injected * index as f64).sin_cos();
                let (re, im) = (f64::from(sample.re), f64::from(sample.im));
                iq(
                    (2.5 * (re * cos - im * sin)) as f32,
                    (2.5 * (re * sin + im * cos)) as f32,
                )
            })
            .collect();

        let (first, second) = received.split_at(4);
        let estimate = estimate_coarse_frequency(first, second, 0.1, 0.99).unwrap();
        assert!(
            (estimate - expected).abs() < 1e-8,
            "offset {injected}, estimate {estimate}"
        );
    }
}

#[test]
fn maps_exact_half_cycle_to_the_lower_endpoint() {
    let first = [iq(1.0, 0.0); 2];
    let second = [iq(-1.0, 0.0); 2];
    assert_eq!(
        estimate_coarse_frequency(&first, &second, 1.0, 1.0),
        Ok(-0.25)
    );
}

#[test]
fn rejects_low_power_and_incoherent_periods() {
    let first = [iq(1.0, 0.0); 2];
    for low in [[iq(0.0, 0.0); 2], [iq(0.01, 0.0); 2]] {
        assert_eq!(
            estimate_coarse_frequency(&first, &low, 0.1, 0.5),
            Err(CoarseFrequencyError::InsufficientPower)
        );
    }
    let incoherent = [iq(1.0, 0.0), iq(-0.9, 0.0)];
    assert_eq!(
        estimate_coarse_frequency(&first, &incoherent, 0.1, 0.5),
        Err(CoarseFrequencyError::InsufficientCorrelation)
    );
}

#[test]
fn rejects_invalid_inputs() {
    let valid = [iq(1.0, 0.0)];
    for (first, second) in [(&[][..], &[][..]), (&valid[..], &[][..])] {
        assert_eq!(
            estimate_coarse_frequency(first, second, 0.1, 0.5),
            Err(CoarseFrequencyError::InvalidLength)
        );
    }
    for invalid in [[iq(f32::NAN, 0.0)], [iq(0.0, f32::INFINITY)]] {
        assert_eq!(
            estimate_coarse_frequency(&valid, &invalid, 0.1, 0.5),
            Err(CoarseFrequencyError::NonFiniteSample)
        );
    }
    for (power, correlation) in [(0.0, 0.5), (f64::INFINITY, 0.5), (0.1, 0.0), (0.1, 1.01)] {
        assert_eq!(
            estimate_coarse_frequency(&valid, &valid, power, correlation),
            Err(CoarseFrequencyError::InvalidThreshold)
        );
    }
}

#[test]
fn accepts_unit_correlation_for_a_single_complex_pair() {
    let first = [iq(0.1, 0.1)];
    let second = [iq(0.7, 1.3)];
    let first_phase = f64::from(first[0].im).atan2(f64::from(first[0].re));
    let second_phase = f64::from(second[0].im).atan2(f64::from(second[0].re));
    let expected = (second_phase - first_phase) / TAU;

    let estimate = estimate_coarse_frequency(&first, &second, 0.0001, 1.0).unwrap();
    assert!((estimate - expected).abs() < 1e-15, "estimate {estimate}");
}

#[test]
fn rejects_zero_correlation_at_the_smallest_positive_threshold() {
    let first = [iq(1.0, 0.0); 2];
    let second = [iq(1.0, 0.0), iq(-1.0, 0.0)];
    assert_eq!(
        estimate_coarse_frequency(&first, &second, 0.1, f64::from_bits(1)),
        Err(CoarseFrequencyError::InsufficientCorrelation)
    );
}

#[test]
fn rejects_measurably_subunit_correlation_at_the_unit_threshold() {
    let first = [iq(1.0, 0.0); 2];
    // The amplitude mismatch puts correlation about 1.25e-11 below unity.
    let second = [iq(1.0, 0.0), iq(1.00001, 0.0)];
    assert_eq!(
        estimate_coarse_frequency(&first, &second, 0.1, 1.0),
        Err(CoarseFrequencyError::InsufficientCorrelation)
    );
}

#[test]
fn preserves_half_cycle_endpoints_for_uneven_periods() {
    for period in [13, 19] {
        let first = vec![iq(1.0, 0.0); period];
        let second = vec![iq(-1.0, 0.0); period];
        assert_eq!(
            estimate_coarse_frequency(&first, &second, 0.01, 0.99),
            Ok(-0.5 / period as f64),
            "period {period}"
        );
    }
}

#[test]
fn preserves_sign_on_both_sides_of_the_half_cycle() {
    let first = [iq(1.0, 0.0); 7];
    let bound = 0.5 / 7.0;
    let positive = [iq(-1.0, 5e-16); 7];
    let negative = [iq(-1.0, -5e-16); 7];
    let positive = estimate_coarse_frequency(&first, &positive, 0.01, 0.99).unwrap();
    let negative = estimate_coarse_frequency(&first, &negative, 0.01, 0.99).unwrap();
    assert!(positive > 0.0 && positive < bound, "estimate {positive}");
    assert!(negative >= -bound && negative < 0.0, "estimate {negative}");
}

#[test]
fn accepts_unit_correlation_for_long_coherent_periods() {
    let reference = iq(0.1, 0.1);
    let rotated = iq(0.7, 1.3);
    let reference_phase = f64::from(reference.im).atan2(f64::from(reference.re));
    let rotated_phase = f64::from(rotated.im).atan2(f64::from(rotated.re));
    let expected_cycles = (rotated_phase - reference_phase) / TAU;

    for period in [256, 4096, 65536] {
        let first = vec![reference; period];
        let second = vec![rotated; period];
        for (a, b, expected) in [
            (&first, &second, expected_cycles),
            (&second, &first, -expected_cycles),
        ] {
            let estimate = estimate_coarse_frequency(a, b, 0.0001, 1.0)
                .unwrap_or_else(|error| panic!("period {period}, expected {expected}: {error}"));
            let cycles = estimate * period as f64;
            assert!(
                (cycles - expected).abs() < 1e-15,
                "period {period}, expected {expected}, observed {cycles}"
            );
        }
    }
}

#[test]
fn rejects_exact_cancellation_across_sample_magnitudes() {
    let first = [iq(1.0, 0.0); 4];
    let large = 1e20;
    let second = [
        iq(large, large),
        iq(1.0, -1.0),
        iq(-large, -large),
        iq(-1.0, 1.0),
    ];
    assert_eq!(
        estimate_coarse_frequency(&first, &second, 0.1, f64::from_bits(1)),
        Err(CoarseFrequencyError::InsufficientCorrelation)
    );
}

#[test]
fn estimate_converts_to_loop_units() {
    let one = radians_per_symbol(0.01, 1).unwrap();
    assert!((one - 0.062_831_9).abs() < 1e-7);
    let four = radians_per_symbol(0.01, 4).unwrap();
    assert!((four - 0.251_327_4).abs() < 1e-7);
    assert_eq!(radians_per_symbol(0.01, 0), None);
    assert_eq!(radians_per_symbol(f64::NAN, 1), None);
    assert_eq!(radians_per_symbol(f64::MAX, 2), None);

    let gains = CostasGains::new(0.22, 0.018, 0.2).unwrap();
    let mut costas = CostasLoop::new(Psk::Qpsk, gains);
    costas.seed_frequency(one).unwrap();
    assert_eq!(costas.frequency(), one);
}
