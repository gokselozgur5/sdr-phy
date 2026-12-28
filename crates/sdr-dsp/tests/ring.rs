use sdr_dsp::{Iq32, IqRing, PhyError};
use std::sync::atomic::{AtomicBool, Ordering};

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

const SENTINEL: Iq32 = Iq32 {
    re: 91.0,
    im: -73.0,
};

#[test]
fn oversized_capacity_is_an_error() {
    assert_eq!(
        IqRing::new(usize::MAX).err(),
        Some(PhyError::InvalidParameter("capacity"))
    );
}

#[test]
fn capacity_above_the_limit_is_an_error() {
    // Only one past the limit: a ring at the limit would write 2 GiB.
    let mut refused = None;
    let allocated = allocation_counter::measure(|| {
        refused = IqRing::new(IqRing::MAX_CAPACITY + 1).err();
    });
    assert_eq!(refused, Some(PhyError::InvalidParameter("capacity")));
    assert_eq!(allocated.count_total, 0);
}

#[test]
fn full_and_empty_rings_keep_defined_bounds() {
    assert_eq!(
        IqRing::new(0).err(),
        Some(PhyError::InvalidParameter("capacity"))
    );

    let ring = IqRing::new(2).expect("capacity");
    let mut empty = [SENTINEL; 3];
    assert_eq!(ring.pop(&mut empty), 0);
    assert_eq!(empty, [SENTINEL; 3]);

    let first = sample(1);
    let second = sample(2);
    let third = sample(3);
    assert_eq!(ring.push(&[first, second, third]), 2);
    assert_eq!(ring.push(&[third]), 0);

    let mut short = [SENTINEL];
    assert_eq!(ring.pop(&mut short), 1);
    assert_eq!(short[0], first);

    let mut rest = [SENTINEL; 2];
    assert_eq!(ring.pop(&mut rest), 1);
    assert_eq!(rest, [second, SENTINEL]);
}

#[test]
fn observer_never_sees_more_than_capacity() {
    const TOTAL: usize = 200_000;
    let ring = IqRing::new(4).expect("capacity");
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let block = [Iq32::default(); 4];
            let mut sent = 0;
            while sent < TOTAL {
                let accepted = ring.push(&block[..(TOTAL - sent).min(4)]);
                sent += accepted;
                if accepted == 0 {
                    std::thread::yield_now();
                }
            }
        });
        scope.spawn(|| {
            let mut block = [Iq32::default(); 4];
            let mut received = 0;
            while received < TOTAL {
                let taken = ring.pop(&mut block);
                received += taken;
                if taken == 0 {
                    std::thread::yield_now();
                }
            }
            done.store(true, Ordering::Release);
        });
        scope.spawn(|| {
            while !done.load(Ordering::Acquire) {
                let seen = ring.occupancy();
                assert!(seen <= ring.capacity(), "occupancy {seen}");
            }
        });
    });
}
