use sdr_dsp::{DspBlock, Iq32, PhyError};
use sdr_sync::{acquisition::GardnerAcquisition, mueller::MuellerMullerTiming};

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
    let anchor = Iq32 { re: 1.0, im: 0.0 };
    timing.push(anchor, anchor);
    assert_eq!(1.0 + 2.0 * timing.fractional_phase(), 2.0);
    assert_eq!(timing.push(Iq32::default(), anchor), 1);
    assert!(timing.fractional_phase() < 0.5);
    timing.reset();
    assert_eq!(timing.fractional_phase(), 0.5);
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
