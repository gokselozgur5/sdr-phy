use sdr_dsp::{DspBlock, Iq32, PhyError};
use sdr_sync::{
    acquisition::{GardnerAcquisition, LinearSymbolClock},
    mueller::MuellerMullerTiming,
};

#[test]
fn gardner_reports_original_sample_positions_after_warmup() {
    let mut timing = GardnerAcquisition::new(0.1, 5, 0.01, 0.001).unwrap();
    let positions: Vec<_> = (0..15)
        .filter_map(|index| timing.push(Iq32::default()).map(|center| (index, center)))
        .collect();
    assert_eq!(positions, [(8, 2.0), (10, 4.0), (12, 6.0), (14, 8.0)]);
}

#[test]
fn mueller_starts_at_the_centered_prior_and_restores_it_on_reset() {
    let mut timing = MuellerMullerTiming::centered_acquisition(0.1, 0.01).unwrap();
    let first = Iq32 { re: 0.5, im: 0.75 };
    let first_decision = Iq32 { re: 1.0, im: 1.0 };
    let second = Iq32 { re: -0.75, im: 0.5 };
    let second_decision = Iq32 { re: -1.0, im: 1.0 };
    let center = |cursor: usize, fraction| 1.0 + 2.0 * (cursor as f64 + fraction);

    for _ in 0..2 {
        let mut cursor = 0;
        assert_eq!(timing.fractional_phase(), 0.5);
        assert_eq!(center(cursor, timing.fractional_phase()), 2.0);
        cursor += timing.push(first, first_decision);
        assert_eq!(cursor, 1);
        assert_eq!(timing.fractional_phase(), 0.5);
        assert_eq!(center(cursor, timing.fractional_phase()), 4.0);

        timing.push(second, second_decision);
        assert!(timing.fractional_phase() < 0.5);
        timing.reset();
    }
}

#[test]
fn centered_constructors_retain_typed_validation() {
    for (acq, count, kp, ki, field) in [
        (f32::NAN, 1, 0.01, 0.001, "gain"),
        (0.1, 0, 0.01, 0.001, "acquisition_centers"),
        (0.1, 1, 0.0, 0.001, "proportional_gain"),
        (0.1, 1, 0.01, f32::INFINITY, "integral_gain"),
    ] {
        assert_eq!(
            GardnerAcquisition::new(acq, count, kp, ki).err(),
            Some(PhyError::InvalidParameter(field))
        );
    }
    assert_eq!(
        MuellerMullerTiming::centered_acquisition(0.1, -0.01).err(),
        Some(PhyError::InvalidParameter("integral_gain"))
    );
}

#[test]
fn gardner_preserves_positions_across_all_splits_and_reset() {
    let input: Vec<_> = (0_u32..48)
        .map(|n| Iq32 {
            re: ((n * n + 3 * n) % 23) as f32 / 11.0 - 1.0,
            im: ((n * n + 7 * n) % 17) as f32 / 8.0 - 1.0,
        })
        .collect();
    let mut timing = GardnerAcquisition::new(0.3, 4, 0.02, 0.001).unwrap();
    let expected: Vec<_> = input
        .iter()
        .filter_map(|&sample| timing.push(sample))
        .collect();
    assert!(expected.iter().any(|position| position.fract() != 0.0));

    for split in 0..=input.len() {
        timing.reset();
        let mut output = vec![0.0; expected.len()];
        let first = timing.process(&input[..split], &mut output).unwrap();
        let second = timing
            .process(&input[split..], &mut output[first..])
            .unwrap();
        assert_eq!(first + second, expected.len());
        assert_eq!(output, expected);
    }
}

#[test]
fn short_output_does_not_consume_warmup_or_modify_output() {
    let input = [Iq32::default(); 11];
    let mut timing = GardnerAcquisition::new(0.1, 5, 0.01, 0.001).unwrap();
    let mut short = [-1.0];
    assert_eq!(
        timing.process(&input, &mut short),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1
        })
    );
    assert_eq!(short, [-1.0]);
    let mut output = [0.0; 2];
    assert_eq!(timing.process(&input, &mut output), Ok(2));
    assert_eq!(output, [2.0, 4.0]);
}

#[test]
fn gardner_handoff_counts_reported_centers() {
    let positions = |acquisition_centers| {
        let mut timing = GardnerAcquisition::new(0.5, acquisition_centers, 0.1, 0.01).unwrap();
        (0..13)
            .filter_map(|index| {
                timing.push(Iq32 {
                    re: if index < 2 { 1.0 } else { 0.0 },
                    im: 0.0,
                })
            })
            .collect::<Vec<_>>()
    };
    let early_handoff = positions(1);
    let later_handoff = positions(2);
    assert_eq!(&early_handoff[..2], &[2.0, 4.0]);
    assert_eq!(&later_handoff[..2], &[2.0, 4.0]);

    // The first two filtered centers are -4/16 and 1/16, with midpoint -4/16.
    let error = 5.0 / 64.0;
    let tracking_gain = f64::from(0.1_f32) + f64::from(0.01_f32);
    assert!((early_handoff[2] - (6.0 + 2.0 * tracking_gain * error)).abs() < 1e-12);
    assert!((later_handoff[2] - (6.0 + error)).abs() < 1e-12);
}

#[test]
fn linear_clock_recovers_constant_sample_rates() {
    for period in [1.9996, 2.0, 2.0004] {
        let mut clock = LinearSymbolClock::default();
        let center = |symbol: usize| 0.75 + symbol as f64 * period;
        for symbol in 1..=128 {
            clock.push(center(symbol)).unwrap();
            assert!((clock.position_at(symbol).unwrap() - center(symbol)).abs() < 1e-10);
        }
        assert!((clock.position_at(1).unwrap() - center(1)).abs() < 1e-10);
    }
}

#[test]
fn linear_clock_matches_batch_regression_for_each_noisy_prefix() {
    let positions = [2.12, 3.94, 6.07, 8.23, 9.89, 12.04, 13.97];
    let mut clock = LinearSymbolClock::default();
    for (index, &position) in positions.iter().enumerate() {
        clock.push(position).unwrap();
        let prefix = &positions[..=index];
        if prefix.len() == 1 {
            assert_eq!(clock.position_at(1), Some(position));
            continue;
        }
        let n = prefix.len() as f64;
        let (sum_x, sum_xx, sum_xy) =
            prefix
                .iter()
                .enumerate()
                .fold((0.0, 0.0, 0.0), |(sx, sxx, sxy), (i, y)| {
                    let x = (i + 1) as f64;
                    (sx + x, sxx + x * x, sxy + x * y)
                });
        let sum_y: f64 = prefix.iter().sum();
        let slope = (n * sum_xy - sum_x * sum_y) / (n * sum_xx - sum_x * sum_x);
        let intercept = (sum_y - slope * sum_x) / n;
        for symbol in 1..=prefix.len() {
            let expected = intercept + slope * symbol as f64;
            assert!((clock.position_at(symbol).unwrap() - expected).abs() < 1e-12);
        }
    }
}

#[test]
fn linear_clock_rejects_invalid_observations_without_advancing() {
    let mut clock = LinearSymbolClock::default();
    assert_eq!(clock.position_at(1), None);
    clock.push(-f64::MAX).unwrap();
    for position in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -f64::MAX] {
        assert_eq!(
            clock.push(position),
            Err(PhyError::InvalidParameter("position"))
        );
    }
    assert_eq!(
        clock.push(f64::MAX),
        Err(PhyError::InvalidParameter("clock fit"))
    );
    assert_eq!(clock.position_at(0), None);
    assert_eq!(clock.position_at(1), Some(-f64::MAX));
    assert_eq!(clock.position_at(2), None);
    clock.push(0.0).unwrap();
    assert_eq!(clock.position_at(2), Some(0.0));
    assert_eq!(
        clock.push(-1.0),
        Err(PhyError::InvalidParameter("position"))
    );
    assert_eq!(clock.position_at(3), None);

    clock.reset();
    assert_eq!(clock.position_at(1), None);
    clock.push(-4.0).unwrap();
    clock.push(-2.0).unwrap();
    assert_eq!(clock.position_at(1), Some(-4.0));
    assert_eq!(clock.position_at(2), Some(-2.0));
    assert_eq!(clock.position_at(usize::MAX), None);
}
