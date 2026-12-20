use sdr_cli::ber::{
    count_errors, expand_sweep, format_report, report_bytes, run_cli, run_sweep, write_reports,
    BerError, Modulation, PointReport, SweepSpec,
};

fn small_sweep() -> SweepSpec {
    SweepSpec {
        seed: 0x5344_525F_5048_5931,
        modulation: Modulation::Bpsk,
        start_db: 0.0,
        stop_db: 2.0,
        step_db: 2.0,
        max_bits: 64,
        max_errors: 200,
    }
}

#[test]
fn writes_seed_modulation_errors_and_bits_in_stable_order() {
    let spec = small_sweep();
    let first = run_sweep(spec).expect("first sweep");
    let second = run_sweep(spec).expect("repeat sweep");
    assert_eq!(first, second);
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].seed, spec.seed);
    assert_eq!(first[0].modulation, Modulation::Bpsk);
    assert_eq!(first[0].bits, 64);
    let line = format_report(first[0]);
    let fields: Vec<&str> = line.trim_end().split(' ').collect();
    assert_eq!(fields.len(), 4);
    assert_eq!(fields[0], spec.seed.to_string());
    assert_eq!(fields[1], "bpsk");
    assert_eq!(fields[2], first[0].errors.to_string());
    assert_eq!(fields[3], first[0].bits.to_string());
    let seed = spec.seed.to_string();
    let cli = run_cli(&[
        "ber", "--seed", &seed, "--mod", "bpsk", "--start", "0", "--stop", "2", "--step", "2",
        "--bits", "64", "--errors", "200",
    ])
    .expect("cli sweep");
    let mut expected = Vec::new();
    for report in &first {
        expected.extend_from_slice(format_report(*report).as_bytes());
    }
    assert_eq!(cli, expected);
}

#[test]
fn rejects_empty_sweeps_impossible_ranges_and_missing_samples() {
    let mut reversed = small_sweep();
    reversed.start_db = 8.0;
    reversed.stop_db = 0.0;
    assert_eq!(expand_sweep(reversed), Err(BerError::ImpossibleRange));

    let mut zero_step = small_sweep();
    zero_step.step_db = 0.0;
    assert_eq!(expand_sweep(zero_step), Err(BerError::ImpossibleRange));

    let mut zero_bits = small_sweep();
    zero_bits.max_bits = 0;
    assert_eq!(expand_sweep(zero_bits), Err(BerError::ImpossibleRange));
    assert_eq!(report_bytes(&[]), Err(BerError::EmptySweep));

    assert_eq!(
        count_errors(&[0, 1, 0, 1], &[0, 1]),
        Err(BerError::MissingSamples {
            expected: 4,
            provided: 2,
        })
    );
    assert_eq!(count_errors(&[0, 1, 1], &[0, 1, 1]), Ok(0));
}

#[test]
fn short_output_preserves_report_bytes() {
    let reports = [PointReport {
        seed: 7,
        modulation: Modulation::Qpsk,
        errors: 3,
        bits: 64,
    }];
    let mut short = [0_u8; 4];
    match write_reports(&reports, &mut short) {
        Err(BerError::BufferTooSmall { required, provided }) => {
            assert!(required > 4);
            assert_eq!(provided, 4);
        }
        other => panic!("expected short buffer, got {other:?}"),
    }
    assert_eq!(short, [0_u8; 4]);
    let mut full = [0_u8; 32];
    let written = write_reports(&reports, &mut full).expect("full buffer");
    assert_eq!(&full[..written], b"7 qpsk 3 64\n");
}
