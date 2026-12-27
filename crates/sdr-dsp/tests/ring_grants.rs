use sdr_dsp::{Iq32, IqRing, PhyError};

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

fn partial_commit_publishes_only_the_prefix() {
    let ring = IqRing::new(4).expect("capacity");
    let mut grant = ring.grant(4).expect("grant");
    let incoming = [sample(1), sample(2), sample(3), sample(4)];
    grant.write_samples(&incoming).expect("write");
    grant.commit(2).expect("commit");
    let mut out = [SENTINEL; 4];
    assert_eq!(ring.pop(&mut out), 2);
    assert_eq!(out, [sample(1), sample(2), SENTINEL, SENTINEL]);
    assert_eq!(ring.pop(&mut out), 0);
    let mut next = ring.grant(2).expect("grant");
    next.write(0, sample(5)).expect("write");
    next.write(1, sample(6)).expect("write");
    next.commit(2).expect("commit");
    assert_eq!(ring.pop(&mut out), 2);
    assert_eq!(&out[..2], &[sample(5), sample(6)]);
}

fn wraparound_grant_feeds_a_slower_consumer() {
    let ring = IqRing::new(4).expect("capacity");
    assert_eq!(ring.push(&[sample(1), sample(2), sample(3)]), 3);
    let mut first = [SENTINEL; 2];
    assert_eq!(ring.pop(&mut first), 2);
    assert_eq!(first, [sample(1), sample(2)]);
    let mut grant = ring.grant(3).expect("grant");
    grant.write(0, sample(4)).expect("write");
    grant.write(1, sample(5)).expect("write");
    grant.write(2, sample(6)).expect("write");
    grant.commit(3).expect("commit");
    let mut one = [SENTINEL; 1];
    assert_eq!(ring.pop(&mut one), 1);
    assert_eq!(one[0], sample(3));
    let mut rest = [SENTINEL; 3];
    assert_eq!(ring.pop(&mut rest), 3);
    assert_eq!(rest, [sample(4), sample(5), sample(6)]);
}

fn paced_grants_wrap_and_drain_in_order() {
    let ring = IqRing::new(5).expect("capacity");
    let grant_pace = [3usize, 1, 4, 2, 5, 2];
    let commit_pace = [2usize, 1, 3, 2, 4, 1];
    let pop_pace = [1usize, 4, 2, 0, 3, 5];
    let mut produced = 0u32;
    let mut consumed = 0u32;
    let mut queued = 0usize;
    let mut saw_wrap = false;
    for step in 0..80 {
        let want = grant_pace[step % grant_pace.len()];
        if queued + want <= 5 {
            let write_pos = produced as usize % 5;
            if write_pos + want > 5 {
                saw_wrap = true;
            }
            let mut grant = ring.grant(want).expect("grant");
            let commit = commit_pace[step % commit_pace.len()].min(want);
            for offset in 0..commit {
                grant
                    .write(offset, sample(produced + offset as u32 + 1))
                    .expect("write");
            }
            grant.commit(commit).expect("commit");
            produced += commit as u32;
            queued += commit;
        }
        let want_pop = pop_pace[step % pop_pace.len()];
        let mut outgoing = vec![SENTINEL; want_pop];
        let taken = ring.pop(&mut outgoing);
        for (offset, actual) in outgoing[..taken].iter().enumerate() {
            assert_eq!(*actual, sample(consumed + offset as u32 + 1));
        }
        consumed += taken as u32;
        queued -= taken;
    }
    let mut rest = [SENTINEL; 5];
    let taken = ring.pop(&mut rest);
    for (offset, actual) in rest[..taken].iter().enumerate() {
        assert_eq!(*actual, sample(consumed + offset as u32 + 1));
    }
    consumed += taken as u32;
    assert_eq!(produced, consumed);
    assert!(saw_wrap, "expected a grant that starts near capacity");
    assert!(consumed > 40, "expected several wraparound cycles");
}

#[test]
fn partial_commit_and_wraparound_keep_fifo_with_paced_consumer() {
    partial_commit_publishes_only_the_prefix();
    wraparound_grant_feeds_a_slower_consumer();
    paced_grants_wrap_and_drain_in_order();
    live_grant_blocks_push_while_pop_continues();
}

fn live_grant_blocks_push_while_pop_continues() {
    let ring = IqRing::new(4).expect("capacity");
    assert_eq!(ring.push(&[sample(1), sample(2)]), 2);
    let mut grant = ring.grant(2).expect("grant");
    assert_eq!(ring.push(&[sample(7)]), 0);
    let mut one = [SENTINEL; 1];
    assert_eq!(ring.pop(&mut one), 1);
    assert_eq!(one[0], sample(1));
    grant.write(0, sample(8)).expect("write");
    grant.write(1, sample(9)).expect("write");
    grant.commit(2).expect("commit");
    let mut rest = [SENTINEL; 3];
    assert_eq!(ring.pop(&mut rest), 3);
    assert_eq!(rest, [sample(2), sample(8), sample(9)]);
}

fn abandoned_grant_stays_invisible(use_commit_zero: bool) {
    let ring = IqRing::new(3).expect("capacity");
    assert_eq!(ring.push(&[sample(1)]), 1);
    {
        let mut grant = ring.grant(2).expect("grant");
        grant.write(0, sample(8)).expect("write");
        grant.write(1, sample(9)).expect("write");
        if use_commit_zero {
            grant.commit(0).expect("commit");
        }
    }
    let mut out = [SENTINEL; 3];
    assert_eq!(ring.pop(&mut out), 1);
    assert_eq!(out[0], sample(1));
    assert_eq!(ring.pop(&mut out), 0);
    assert_eq!(ring.push(&[sample(2), sample(3)]), 2);
    assert_eq!(ring.pop(&mut out), 2);
    assert_eq!(&out[..2], &[sample(2), sample(3)]);
}

#[test]
fn abandoned_reservation_stays_invisible_and_overspan_commit_is_rejected() {
    abandoned_grant_stays_invisible(false);
    abandoned_grant_stays_invisible(true);
    overspan_commit_keeps_the_grant_live();
}

fn overspan_commit_keeps_the_grant_live() {
    let ring = IqRing::new(3).expect("capacity");
    let mut grant = ring.grant(2).expect("grant");
    grant.write(0, sample(1)).expect("write");
    grant.write(1, sample(2)).expect("write");
    assert_eq!(
        grant.commit(3),
        Err(PhyError::InvalidParameter("commit length"))
    );
    let mut out = [SENTINEL; 2];
    assert_eq!(ring.pop(&mut out), 0);
    grant.commit(2).expect("retry");
    assert_eq!(ring.pop(&mut out), 2);
    assert_eq!(out, [sample(1), sample(2)]);

    let wrap = IqRing::new(4).expect("capacity");
    assert_eq!(wrap.push(&[sample(1), sample(2), sample(3)]), 3);
    let mut skip = [SENTINEL; 2];
    assert_eq!(wrap.pop(&mut skip), 2);
    let mut wrapped = wrap.grant(3).expect("grant");
    wrapped.write(0, sample(4)).expect("write");
    wrapped.write(1, sample(5)).expect("write");
    wrapped.write(2, sample(6)).expect("write");
    assert_eq!(
        wrapped.commit(wrapped.len() + 1),
        Err(PhyError::InvalidParameter("commit length"))
    );
    wrapped.commit(3).expect("commit");
    grant_error_rows_leave_fifo_unchanged();
}

fn grant_error_rows_leave_fifo_unchanged() {
    let ring = IqRing::new(4).expect("capacity");
    assert_eq!(
        ring.grant(0).err(),
        Some(PhyError::InvalidParameter("grant length"))
    );
    assert_eq!(
        ring.grant(5).err(),
        Some(PhyError::InvalidParameter("grant length"))
    );
    assert_eq!(ring.push(&[sample(1), sample(2), sample(3)]), 3);
    assert_eq!(
        ring.grant(2).err(),
        Some(PhyError::BufferTooSmall {
            required: 2,
            provided: 1
        })
    );
    let empty = IqRing::new(4).expect("capacity");
    let mut full = empty.grant(4).expect("grant");
    full.write_samples(&[sample(1), sample(2), sample(3), sample(4)])
        .expect("write");
    full.commit(4).expect("commit");
    assert_eq!(empty.push(&[sample(5)]), 0);
    let live = IqRing::new(4).expect("capacity");
    let mut grant = live.grant(2).expect("grant");
    assert_eq!(
        live.grant(1).err(),
        Some(PhyError::InvalidParameter("grant"))
    );
    grant.write(0, sample(1)).expect("write");
    assert_eq!(
        grant.write(grant.len(), sample(9)),
        Err(PhyError::InvalidParameter("grant offset"))
    );
    assert_eq!(
        grant.write_samples(&[sample(2), sample(3), sample(4)]),
        Err(PhyError::InvalidParameter("write length"))
    );
    grant.commit(1).expect("commit");
    let mut out = [SENTINEL; 1];
    assert_eq!(live.pop(&mut out), 1);
    assert_eq!(out[0], sample(1));
    assert_eq!(
        grant.write(0, sample(7)),
        Err(PhyError::InvalidParameter("grant"))
    );
}

#[test]
fn full_ring_grant_is_counted() {
    let ring = IqRing::new(4).expect("capacity");
    let incoming = [sample(1), sample(2), sample(3), sample(4)];
    assert_eq!(ring.push(&incoming), 4);
    assert_eq!(
        ring.grant(1).err(),
        Some(PhyError::BufferTooSmall {
            required: 1,
            provided: 0
        })
    );
    assert_eq!(ring.rejected(), 1);
}

#[test]
fn forgotten_grant_can_be_cleared() {
    let mut ring = IqRing::new(4).expect("capacity");
    let mut leaked = ring.grant(2).expect("grant");
    leaked.write(0, sample(8)).expect("write");
    std::mem::forget(leaked);
    assert_eq!(ring.push(&[sample(1)]), 0);
    ring.clear_grant();
    assert_eq!(ring.push(&[sample(1)]), 1);
    let mut out = [SENTINEL; 2];
    assert_eq!(ring.pop(&mut out), 1);
    assert_eq!(out, [sample(1), SENTINEL]);
}
