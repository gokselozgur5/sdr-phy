use sdr_dsp::{Iq32, PhyError};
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

#[test]
fn keeps_the_previous_decision_without_a_clear_winner() {
    let reference = [iq(1.0, 0.0)];
    for margin in [0.0, 0.1] {
        let mut resolver = QuarterTurnResolver::new(margin).unwrap();
        assert_eq!(resolver.resolve(&[iq(-1.0, 0.0)], &reference), Ok(Some(2)));
        for received in [iq(1.0, 1.0), iq(0.0, 0.0)] {
            assert_eq!(resolver.resolve(&[received], &reference), Ok(None));
            assert_eq!(resolver.turns(), 2);
        }
    }
    // Normalized scores here are 0.8 and 0.6 at any signal level.
    for scale in [1e-3, 1.0, 1e3] {
        let received = [iq(0.8 * scale, 0.6 * scale)];
        let mut strict = QuarterTurnResolver::new(0.3).unwrap();
        assert_eq!(strict.resolve(&received, &reference), Ok(None));
        let mut loose = QuarterTurnResolver::new(0.1).unwrap();
        assert_eq!(loose.resolve(&received, &reference), Ok(Some(0)));
    }
}

#[test]
fn rejects_invalid_input_and_keeps_the_decision() {
    for margin in [-0.1, 1.0, 1.5, f64::NAN, f64::INFINITY] {
        let error = QuarterTurnResolver::new(margin).unwrap_err();
        assert_eq!(error, PhyError::InvalidParameter("ambiguity margin"));
    }
    // A quarter turn leads by exactly 1, so 0.999 can still be exceeded.
    let mut widest = QuarterTurnResolver::new(0.999).unwrap();
    let turned = widest.resolve(&[iq(0.0, 1.0)], &[iq(1.0, 0.0)]);
    assert_eq!(turned, Ok(Some(1)));
    let mut resolver = QuarterTurnResolver::new(0.1).unwrap();
    let one = [iq(1.0, 0.0)];
    assert_eq!(resolver.resolve(&[iq(0.0, 1.0)], &one), Ok(Some(1)));
    let two = [iq(1.0, 0.0); 2];
    let nan = [iq(f32::NAN, 0.0)];
    let infinite = [iq(0.0, f32::INFINITY)];
    for (received, reference) in [
        (&[][..], &[][..]),
        (&one, &two),
        (&two, &one),
        (&nan, &one),
        (&one, &infinite),
    ] {
        let result = resolver.resolve(received, reference);
        assert!(matches!(result, Err(PhyError::InvalidParameter(_))));
        assert_eq!(resolver.turns(), 1);
    }
}
