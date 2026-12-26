use sdr_dsp::Iq32;
use sdr_sync::mueller::MuellerMullerTiming;

// Every decision is +1, so the detector error is this sample minus the last one.
// Each row is (sample, expected error, clamped correction at gain 0.25).
fn check_trace(start: f64, rows: &[(f32, f64, f64)], crossing: (usize, f64)) {
    let decision = Iq32 { re: 1.0, im: 0.0 };
    let mut timing = MuellerMullerTiming::new(0.25, 0.0)
        .unwrap()
        .with_initial_fraction(start)
        .unwrap();
    let mut cursor = 0;
    let mut position = start;
    for (index, &(sample, error, correction)) in rows.iter().enumerate() {
        let advance = timing.push(
            Iq32 {
                re: sample,
                im: 0.0,
            },
            decision,
        );
        cursor += advance;
        position += 1.0 + correction;
        let fraction = timing.fractional_phase();
        println!(
            "cursor {cursor} fraction {fraction:.6} error {}",
            timing.timing_error()
        );
        assert_eq!(timing.timing_error(), error);
        assert!((cursor as f64 + fraction - position).abs() < 1e-12);
        if index == 1 {
            assert_eq!(advance, crossing.0);
            assert!((fraction - crossing.1).abs() < 1e-12);
        }
    }
    timing.reset();
    assert_eq!(timing.timing_error(), 0.0);
}

#[test]
fn borrows_an_interval_when_the_correction_crosses_downward() {
    let rows = [
        (4.0, 0.0, 0.0),
        (3.0, -1.0, -0.25),
        (2.5, -0.5, -0.125),
        (0.5, -2.0, -0.25),
        (1.0, 0.5, 0.125),
    ];
    check_trace(0.1, &rows, (0, 0.85));
}

#[test]
fn skips_an_interval_when_the_correction_crosses_upward() {
    let rows = [
        (1.0, 0.0, 0.0),
        (2.0, 1.0, 0.25),
        (2.5, 0.5, 0.125),
        (4.5, 2.0, 0.25),
        (4.0, -0.5, -0.125),
    ];
    check_trace(0.9, &rows, (2, 0.15));
}
