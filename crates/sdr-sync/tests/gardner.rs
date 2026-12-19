use sdr_dsp::{DspBlock, Iq32, PhyError};
use sdr_sync::gardner::GardnerTiming;

fn alternating_pulses<const N: usize>(delay: f64) -> [Iq32; N] {
    std::array::from_fn(|index| {
        let pulse = ((index as f64 - 1.0 - delay) * std::f64::consts::FRAC_PI_2).cos() as f32;
        Iq32 {
            re: 0.6 * pulse,
            im: 0.8 * pulse,
        }
    })
}

#[test]
fn equal_early_and_late_offsets_give_opposite_errors() {
    let error = |delay| {
        let mut recovery = GardnerTiming::new(0.0, 0.1).unwrap();
        let count = alternating_pulses::<6>(delay)
            .into_iter()
            .filter_map(|sample| recovery.push(sample))
            .count();
        assert_eq!(count, 2);
        recovery.timing_error()
    };

    let early = error(0.2);
    let late = error(-0.2);
    assert!(early > 0.0 && late < 0.0);
    assert!((early + late).abs() < 1e-6);
    assert!(error(0.0).abs() < 1e-6);
}

#[test]
fn feedback_moves_the_next_center_across_input_boundaries() {
    for (delay, expected_index) in [(0.2, 7), (-0.2, 6)] {
        let mut recovery = GardnerTiming::new(0.0, 2.0).unwrap();
        let indices: Vec<_> = alternating_pulses::<8>(delay)
            .into_iter()
            .enumerate()
            .filter_map(|(index, sample)| recovery.push(sample).map(|_| index))
            .collect();
        assert_eq!(indices, [3, 5, expected_index]);
    }
}

#[test]
fn every_input_split_preserves_symbols_count_and_timing() {
    for delay in [-0.4, 0.0, 0.4] {
        let input = alternating_pulses::<47>(delay);
        let mut whole = GardnerTiming::new(0.125, 1.0).unwrap();
        let mut expected = [Iq32::default(); 47];
        let count = whole.process(&input, &mut expected).unwrap();

        for split in 0..=input.len() {
            let mut chunked = GardnerTiming::new(0.125, 1.0).unwrap();
            let mut output = [Iq32::default(); 47];
            let first = chunked
                .process(&input[..split], &mut output[..count])
                .unwrap();
            let second = chunked
                .process(&input[split..], &mut output[first..count])
                .unwrap();

            assert_eq!(first + second, count, "split at {split}");
            assert_eq!(output[..count], expected[..count], "split at {split}");
            assert_eq!(chunked.timing_error(), whole.timing_error());
            assert_eq!(chunked.fractional_phase(), whole.fractional_phase());
        }
    }
}

#[test]
fn short_output_leaves_pending_center_and_output_untouched() {
    let input = alternating_pulses::<17>(0.3);
    let mut recovery = GardnerTiming::new(0.125, 1.0).unwrap();
    let mut prefix = [Iq32::default(); 1];
    assert_eq!(recovery.process(&input[..5], &mut prefix).unwrap(), 1);
    let mut reference = recovery.clone();
    let mut expected = [Iq32::default(); 12];
    let required = reference.process(&input[5..], &mut expected).unwrap();

    let sentinel = Iq32 { re: 2.0, im: -2.0 };
    let mut output = [sentinel; 12];
    let provided = required - 1;
    assert_eq!(
        recovery.process(&input[5..], &mut output[..provided]),
        Err(PhyError::BufferTooSmall { required, provided })
    );
    assert_eq!(output, [sentinel; 12]);
    assert_eq!(recovery.timing_error(), 0.0);
    assert_eq!(recovery.fractional_phase(), 0.125);

    assert_eq!(
        recovery.process(&input[5..], &mut output[..required]),
        Ok(required)
    );
    assert_eq!(output[..required], expected[..required]);
    assert_eq!(recovery.timing_error(), reference.timing_error());
    assert_eq!(recovery.fractional_phase(), reference.fractional_phase());
}

#[test]
fn reset_restores_startup_delay_and_silence_keeps_nominal_timing() {
    let mut recovery = GardnerTiming::new(0.375, 1.0).unwrap();
    let input = alternating_pulses::<17>(0.3);
    for sample in input {
        recovery.push(sample);
    }
    assert_ne!(recovery.timing_error(), 0.0);

    recovery.reset();
    assert_eq!(recovery.timing_error(), 0.0);
    assert_eq!(recovery.fractional_phase(), 0.375);
    let silence = Iq32::default();
    assert_eq!(recovery.process(&[silence; 3], &mut []), Ok(0));
    assert_eq!(recovery.push(silence), Some(silence));
    for _ in 0..8 {
        assert_eq!(recovery.push(silence), None);
        assert_eq!(recovery.push(silence), Some(silence));
        assert_eq!(recovery.timing_error(), 0.0);
        assert_eq!(recovery.fractional_phase(), 0.375);
    }
}

#[test]
fn rejects_invalid_initial_phase_and_gain() {
    for fraction in [-0.1, 1.0, f32::INFINITY, f32::NAN] {
        assert!(matches!(
            GardnerTiming::new(fraction, 1.0),
            Err(PhyError::InvalidParameter("initial_fraction"))
        ));
    }
    for gain in [-1.0, 0.0, f32::INFINITY, f32::NAN] {
        assert!(matches!(
            GardnerTiming::new(0.0, gain),
            Err(PhyError::InvalidParameter("gain"))
        ));
    }
}

#[test]
fn feedback_changes_the_interpolated_symbol_value() {
    let mut recovery = GardnerTiming::new(0.0, 1.0).unwrap();
    let mut symbols = (0..7).filter_map(|index| {
        recovery.push(Iq32 {
            re: index as f32,
            im: 0.0,
        })
    });
    assert_eq!(symbols.next().unwrap().re, 1.0);
    assert_eq!(symbols.next().unwrap().re, 3.0);
    assert_eq!(symbols.next().unwrap().re, 4.5);
    assert_eq!(symbols.next(), None);
}

#[test]
fn scheduled_handoff_matches_a_linear_signal_trace() {
    let acquisition_gain = 0.003_f32;
    let proportional_gain = 0.0002_f32;
    let integral_gain = 0.00001_f32;
    let mut timing =
        GardnerTiming::with_tracking(0.25, acquisition_gain, 3, proportional_gain, integral_gain)
            .unwrap();
    // A linear signal interpolates to its absolute sample position.
    // Compute center positions directly, with no streaming interpolator.
    let mut center = 1.25_f64;
    let mut midpoint = 0.0;
    let mut previous = 0.0;
    let mut drift = 0.0_f64;
    let mut index = 0;
    for sample_index in 0..40 {
        let symbol = timing.push(Iq32 {
            re: sample_index as f32,
            im: 0.0,
        });
        if sample_index != center.floor() as usize + 2 {
            assert_eq!(symbol, None);
            continue;
        }
        assert!((f64::from(symbol.unwrap().re) - center).abs() < 5e-6);
        let error = if index == 0 {
            0.0
        } else {
            (previous - center) * midpoint
        };
        assert!((timing.timing_error() - error).abs() < 2e-4);
        let correction = if index < 3 {
            f64::from(acquisition_gain) * error
        } else {
            drift = (drift + f64::from(integral_gain) * error).clamp(-0.002, 0.002);
            drift + f64::from(proportional_gain) * error
        };
        let half_period = 1.0 + correction.clamp(-0.25, 0.25);
        previous = center;
        midpoint = center + half_period;
        center = midpoint + half_period;
        assert!((timing.fractional_phase() - center.fract()).abs() < 5e-6);
        index += 1;
    }
    assert!(index > 3);
}

#[test]
fn scheduled_tracking_survives_splits_retries_and_reset() {
    let input = alternating_pulses::<47>(0.3);
    let make = || GardnerTiming::with_tracking(0.125, 0.1, 2, 0.02, 0.01).unwrap();
    let mut whole = make();
    let mut expected = [Iq32::default(); 47];
    let count = whole.process(&input, &mut expected).unwrap();

    for split in 0..=input.len() {
        let mut chunked = make();
        let mut output = [Iq32::default(); 47];
        let first = chunked.process(&input[..split], &mut output).unwrap();
        let required = count - first;
        if required > 0 {
            let sentinel = Iq32 { re: 2.0, im: -2.0 };
            output[first..].fill(sentinel);
            let provided = required - 1;
            let phase = chunked.fractional_phase();
            let error = chunked.timing_error();
            assert_eq!(
                chunked.process(&input[split..], &mut output[first..first + provided]),
                Err(PhyError::BufferTooSmall { required, provided })
            );
            assert!(output[first..].iter().all(|&sample| sample == sentinel));
            assert_eq!(chunked.fractional_phase(), phase);
            assert_eq!(chunked.timing_error(), error);
        }
        assert_eq!(
            chunked.process(&input[split..], &mut output[first..count]),
            Ok(required)
        );
        assert_eq!(output[..count], expected[..count], "split at {split}");
        assert_eq!(chunked.fractional_phase(), whole.fractional_phase());
        assert_eq!(chunked.timing_error(), whole.timing_error());
    }

    whole.reset();
    let mut replay = [Iq32::default(); 47];
    assert_eq!(whole.process(&input, &mut replay), Ok(count));
    assert_eq!(replay, expected);
}

#[test]
fn scheduled_tracking_clamps_integrated_drift_in_both_directions() {
    for sign in [-1.0_f32, 1.0] {
        let mut timing = GardnerTiming::with_tracking(0.0, 0.1, 1, 0.0001, 1.0).unwrap();
        // The detector sees centers 1 and -1 with a signed unit midpoint.
        for re in [0.0, 1.0, sign, -1.0, 0.0, 0.0] {
            timing.push(Iq32 { re, im: 0.0 });
        }
        assert_eq!(timing.timing_error(), 2.0 * f64::from(sign));
        let half_period = 1.0 + f64::from(sign) * (0.002 + 2.0 * f64::from(0.0001_f32));
        assert!((timing.fractional_phase() - (2.0 * half_period).fract()).abs() < 1e-12);
    }
}

#[test]
fn scheduled_tracking_rejects_invalid_configuration() {
    for (fraction, acquisition, centers, kp, ki, parameter) in [
        (1.0, 0.1, 1, 0.02, 0.01, "initial_fraction"),
        (0.0, 0.1, 0, 0.02, 0.01, "acquisition_centers"),
    ] {
        assert_eq!(
            GardnerTiming::with_tracking(fraction, acquisition, centers, kp, ki).err(),
            Some(PhyError::InvalidParameter(parameter))
        );
    }
    for gain in [-1.0, -0.0, 0.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        for (acquisition, kp, ki, parameter) in [
            (gain, 0.02, 0.01, "gain"),
            (0.1, gain, 0.01, "proportional_gain"),
            (0.1, 0.02, gain, "integral_gain"),
        ] {
            assert_eq!(
                GardnerTiming::with_tracking(0.0, acquisition, 1, kp, ki).err(),
                Some(PhyError::InvalidParameter(parameter))
            );
        }
    }
}
