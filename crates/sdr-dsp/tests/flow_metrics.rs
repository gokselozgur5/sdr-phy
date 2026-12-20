use sdr_dsp::{Iq32, IqRing};

fn sample(index: u32) -> Iq32 {
    Iq32 {
        re: index as f32,
        im: -(index as f32),
    }
}

const SENTINEL: Iq32 = Iq32 {
    re: 91.0,
    im: -73.0,
};

#[test]
fn replay_schedules_cover_full_queue_and_empty_read() {
    let ring = IqRing::new(4).expect("capacity");
    let mut empty = [SENTINEL; 2];
    assert_eq!(ring.pop(&mut empty), 0);
    assert_eq!(empty, [SENTINEL; 2]);
    assert_eq!(ring.occupancy(), 0);
    assert_eq!(ring.high_water(), 0);

    assert_eq!(ring.push(&[sample(1), sample(2)]), 2);
    assert_eq!(ring.occupancy(), 2);
    assert_eq!(ring.push(&[sample(3), sample(4), sample(5)]), 2);
    assert_eq!(ring.occupancy(), 4);
    assert_eq!(ring.high_water(), 4);
    assert_eq!(ring.push(&[sample(6)]), 0);
    assert_eq!(ring.occupancy(), 4);

    let mut one = [SENTINEL; 1];
    assert_eq!(ring.pop(&mut one), 1);
    assert_eq!(one[0], sample(1));
    assert_eq!(ring.occupancy(), 3);
    assert_eq!(ring.high_water(), 4);
}
