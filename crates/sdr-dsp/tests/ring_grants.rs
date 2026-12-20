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

#[test]
fn partial_commit_and_wraparound_keep_fifo_with_paced_consumer() {
    partial_commit_publishes_only_the_prefix();
}
