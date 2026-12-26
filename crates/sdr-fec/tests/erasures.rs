use sdr_fec::ViterbiTrellis;

/// Costs of the zero and one successors of state zero after one pair.
fn successors(soft: [i8; 2]) -> [Option<u16>; 2] {
    let mut trellis = ViterbiTrellis::new();
    trellis.step(soft);
    // The newest of six state bits is the most significant one.
    [trellis.metrics()[0], trellis.metrics()[1 << 5]]
}

#[test]
fn erased_samples_prefer_neither_hypothesis() {
    assert_eq!(successors([0, 0]), [Some(0), Some(0)]);
    assert_eq!(successors([0, 127]), [Some(127), Some(0)]);
    assert_eq!(successors([0, -127]), [Some(0), Some(127)]);
}
