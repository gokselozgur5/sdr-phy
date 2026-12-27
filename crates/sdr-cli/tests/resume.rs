use sdr_cli::ber::{run_sweep, BerError, Modulation, PointReport, SweepSpec};
use sdr_cli::resume::resume;

const SPEC: SweepSpec = SweepSpec {
    seed: 7,
    modulation: Modulation::Qpsk,
    start_db: 0.0,
    stop_db: 2.0,
    step_db: 1.0,
    max_bits: 512,
    max_errors: 1_000,
};

fn full() -> Vec<PointReport> {
    run_sweep(SPEC).expect("sweep")
}

#[test]
fn resumed_sweep_matches_uninterrupted_run() {
    let full = full();
    assert_eq!(full.len(), 3);
    for done in [0, 1, 3] {
        assert_eq!(resume(SPEC, &full[..done]).as_ref(), Ok(&full));
    }
}

#[test]
fn completed_points_are_not_measured_again() {
    let full = full();
    let mut kept = full[0];
    kept.errors += 1;
    let resumed = resume(SPEC, &[kept]).expect("resume");
    assert_eq!(resumed, [kept, full[1], full[2]]);
}
