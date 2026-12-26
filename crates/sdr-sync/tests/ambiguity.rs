use sdr_dsp::Iq32;
use sdr_sync::ambiguity::QuarterTurnResolver;

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

#[test]
fn reports_a_counterclockwise_quarter_turn_and_corrects_it() {
    let mut resolver = QuarterTurnResolver::new(0.1).unwrap();
    let decision = resolver.resolve(&[iq(0.0, 1.0)], &[iq(1.0, 0.0)]);
    assert_eq!(decision, Ok(Some(1)));
    assert_eq!(resolver.correct(iq(0.0, 1.0)), iq(1.0, 0.0));
}

#[test]
fn recovers_every_rotation_of_a_qpsk_word() {
    let word = [iq(1.0, 1.0), iq(-1.0, 1.0), iq(1.0, -1.0), iq(1.0, 1.0)];
    let mut resolver = QuarterTurnResolver::new(0.1).unwrap();
    let mut turn = iq(1.0, 0.0);
    for turns in 0..4 {
        let received = word.map(|symbol| symbol * turn);
        assert_eq!(resolver.resolve(&received, &word), Ok(Some(turns)));
        assert_eq!(resolver.turns(), turns);
        assert_eq!(received.map(|symbol| resolver.correct(symbol)), word);
        turn = turn * iq(0.0, 1.0);
    }
}
