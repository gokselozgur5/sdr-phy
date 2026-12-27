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

#[test]
fn mixed_or_oversized_runs_are_refused() {
    let full = full();
    let mut other_seed = full[0];
    other_seed.seed += 1;
    let mut other_modulation = full[0];
    other_modulation.modulation = Modulation::Bpsk;
    let mut too_long = full.clone();
    too_long.push(full[2]);
    let cases = [
        (vec![other_seed], "seed"),
        (vec![full[0], other_modulation], "modulation"),
        (too_long, "completed"),
    ];
    for (completed, name) in cases {
        let refused = Err(BerError::InvalidParameter(name));
        assert_eq!(resume(SPEC, &completed), refused);
    }
}

#[test]
fn reports_from_other_stop_limits_are_refused() {
    let full = full();
    for max_bits in [1024, 256] {
        let spec = SweepSpec { max_bits, ..SPEC };
        let refused = Err(BerError::InvalidParameter("completed"));
        assert_eq!(resume(spec, &full[..1]), refused, "max_bits {max_bits}");
    }
}

#[test]
fn sweep_stopped_by_errors_resumes_from_every_prefix() {
    let spec = SweepSpec {
        max_errors: 5,
        ..SPEC
    };
    let full = run_sweep(spec).expect("sweep");
    assert!(full.iter().any(|report| report.bits < spec.max_bits));
    for done in 0..=full.len() {
        assert_eq!(resume(spec, &full[..done]).as_ref(), Ok(&full));
    }
}
