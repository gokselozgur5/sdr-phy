use sdr_dsp::Iq32;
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
