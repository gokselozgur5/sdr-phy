use sdr_dsp::{Iq32, PhyError};
use sdr_viz::ConstellationHistory;

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

fn shown(history: &ConstellationHistory) -> Vec<(f32, f32)> {
    history.points().map(|point| (point.re, point.im)).collect()
}

#[test]
fn qpsk_and_rotated_points_are_unchanged() {
    let ideal = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    let mut history = ConstellationHistory::new(4).unwrap();
    history.push(&ideal.map(|(re, im)| iq(re, im)));
    assert_eq!(shown(&history), ideal);
    history.reset();
    assert_eq!(shown(&history), []);
    // (1, 1) scaled by two and rotated a quarter turn.
    history.push(&[iq(-2.0, 2.0)]);
    assert_eq!(shown(&history), [(-2.0, 2.0)]);
}

#[test]
fn nonfinite_samples_neither_appear_nor_evict() {
    let mut history = ConstellationHistory::new(2).unwrap();
    history.push(&[
        iq(1.0, 1.0),
        iq(f32::NAN, 0.0),
        iq(-1.0, 1.0),
        iq(1.0, -1.0),
    ]);
    assert_eq!(shown(&history), [(-1.0, 1.0), (1.0, -1.0)]);
    history.push(&[iq(f32::INFINITY, 0.0), iq(0.0, f32::NEG_INFINITY)]);
    history.push(&[iq(0.0, f32::NAN)]);
    assert_eq!(shown(&history), [(-1.0, 1.0), (1.0, -1.0)]);
}

#[test]
fn unusable_capacity_is_rejected() {
    for capacity in [0, usize::MAX] {
        assert!(matches!(
            ConstellationHistory::new(capacity),
            Err(PhyError::InvalidParameter("capacity"))
        ));
    }
}
