use sdr_dsp::{Iq32, IqRing};

fn sample(index: u32) -> Iq32 {
    Iq32 {
        re: index as f32,
        im: -(index as f32),
    }
}

#[test]
fn fifo_order_holds_across_repeated_wraparound() {
    let ring = IqRing::new(5).expect("capacity");
    let mut produced = 0u32;
    let mut consumed = 0u32;
    let push_pace = [3usize, 1, 4, 2, 5, 0, 2];
    let pop_pace = [1usize, 4, 2, 0, 3, 5, 1];

    for step in 0..80 {
        let want_push = push_pace[step % push_pace.len()];
        let incoming: Vec<_> = (0..want_push)
            .map(|offset| sample(produced + offset as u32))
            .collect();
        produced += ring.push(&incoming) as u32;

        let want_pop = pop_pace[step % pop_pace.len()];
        let mut outgoing = vec![
            Iq32 {
                re: 99.0,
                im: -99.0
            };
            want_pop
        ];
        let taken = ring.pop(&mut outgoing);
        for (offset, actual) in outgoing[..taken].iter().enumerate() {
            assert_eq!(*actual, sample(consumed + offset as u32));
        }
        consumed += taken as u32;
    }

    let mut rest = [Iq32::default(); 5];
    let taken = ring.pop(&mut rest);
    for (offset, actual) in rest[..taken].iter().enumerate() {
        assert_eq!(*actual, sample(consumed + offset as u32));
    }
    consumed += taken as u32;
    assert_eq!(produced, consumed);
    assert!(consumed > 40, "expected several wraparound cycles");
}
