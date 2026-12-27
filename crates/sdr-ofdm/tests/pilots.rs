use sdr_dsp::Iq32;
use sdr_ofdm::estimate_pilots;

const fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

const H: Iq32 = iq(0.5, -0.25);

#[test]
fn estimate_divides_the_received_pilot_by_the_sent_one() {
    let mut estimates = [iq(0.0, 0.0)];
    let count = estimate_pilots(&[iq(0.0, 1.0)], &[iq(0.25, 0.5)], &mut estimates);
    assert_eq!((count, estimates), (Ok(1), [H]));
}

#[test]
fn estimate_leaves_the_output_unchanged_on_error() {
    let mut estimates = [iq(7.0, 7.0); 2];
    let sent = [iq(1.0, 0.0), iq(0.0, 0.0)];
    assert!(estimate_pilots(&sent, &sent, &mut estimates).is_err());
    assert!(estimate_pilots(&sent[..1], &sent, &mut estimates).is_err());
    assert!(estimate_pilots(&sent, &sent, &mut estimates[..1]).is_err());
    assert_eq!(estimates, [iq(7.0, 7.0); 2]);
}
