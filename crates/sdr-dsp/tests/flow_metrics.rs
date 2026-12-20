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
    replay_paced_wraparound();
}

fn replay_paced_wraparound() {
    let ring = IqRing::new(5).expect("capacity");
    let push_pace = [3usize, 1, 4, 2, 5, 0, 2];
    let pop_pace = [1usize, 4, 2, 0, 3, 5, 1];
    let mut produced = 0u32;
    let mut consumed = 0u32;
    let mut queued = 0usize;
    for step in 0..40 {
        let want_push = push_pace[step % push_pace.len()];
        let incoming: Vec<_> = (0..want_push)
            .map(|offset| sample(produced + offset as u32))
            .collect();
        let accepted = ring.push(&incoming);
        produced += accepted as u32;
        queued += accepted;
        assert_eq!(ring.occupancy(), queued);
        let want_pop = pop_pace[step % pop_pace.len()];
        let mut outgoing = vec![SENTINEL; want_pop];
        let taken = ring.pop(&mut outgoing);
        consumed += taken as u32;
        queued -= taken;
        assert_eq!(ring.occupancy(), queued);
        assert!(ring.high_water() <= 5);
        assert!(ring.high_water() >= queued);
    }
    assert_eq!(produced - consumed, queued as u32);
    assert!(ring.high_water() > 0);
}
