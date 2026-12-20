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

#[test]
fn partial_commit_and_wraparound_keep_fifo_with_paced_consumer() {
    partial_commit_publishes_only_the_prefix();
    wraparound_grant_feeds_a_slower_consumer();
}
