use std::time::Duration;

use sdr_dsp::Iq32;
use sdr_viz::{PeakHold, Spectrum, DISPLAY_FLOOR_DB};

#[test]
fn rising_and_falling_tone_decays_by_recording_time() {
    let samples: Vec<_> = [0.25, 1.0, 0.125, 0.125, 0.125]
        .into_iter()
        .flat_map(|a| {
            [
                Iq32 { re: a, im: 0.0 },
                Iq32 { re: 0.0, im: a },
                Iq32 { re: -a, im: 0.0 },
                Iq32 { re: 0.0, im: -a },
            ]
        })
        .collect();
    let rows = Spectrum::new(4, 4).unwrap().rows(&samples).unwrap();
    let step = Duration::from_millis(250);
    let mut dense = PeakHold::new(8.0).unwrap();
    let mut sparse = PeakHold::new(8.0).unwrap();
    for hold in [&mut dense, &mut sparse] {
        let first = hold.update(&rows[0], Duration::ZERO).unwrap().nth(1);
        assert_eq!(first, Some(rows[0][1]));
        assert_eq!(hold.update(&rows[1], step).unwrap().nth(1), Some(0.0));
    }
    for (index, row) in rows[2..].iter().enumerate() {
        let peaks: Vec<_> = dense.update(row, step).unwrap().collect();
        assert_eq!(peaks[1], -2.0 * (index + 1) as f32);
        assert_eq!(peaks[3], DISPLAY_FLOOR_DB);
    }
    assert_eq!(
        sparse.update(&rows[4], step * 3).unwrap().nth(1),
        Some(-6.0)
    );
}

#[test]
fn bin_count_change_resets_peaks_and_decay_stops_at_floor() {
    let mut hold = PeakHold::new(10.0).unwrap();
    assert_eq!(hold.update(&[0.0; 2], Duration::ZERO).unwrap().count(), 2);
    let row = [-30.0, -50.0, -10.0];
    let reset: Vec<_> = hold.update(&row, Duration::ZERO).unwrap().collect();
    assert_eq!(reset, row);
    let silent = [DISPLAY_FLOOR_DB; 3];
    let elapsed = Duration::from_secs(30);
    let expired: Vec<_> = hold.update(&silent, elapsed).unwrap().collect();
    assert_eq!(expired, silent);
}
