use sdr_cli::ber::{expand_sweep, run_sweep, Modulation, SweepSpec};
const TARGET_BER: f64 = 1e-4;

fn crossing_db(modulation: Modulation, start_db: f64, stop_db: f64) -> f64 {
    let spec = SweepSpec {
        seed: 0x5344_525F_5048_5931,
        modulation,
        start_db,
        stop_db,
        step_db: 1.0,
        max_bits: 1_000_000,
        max_errors: 200,
    };
    let grid = expand_sweep(spec).expect("grid");
    let reports = run_sweep(spec).expect("sweep");
    let curve: Vec<(f64, f64)> = grid
        .into_iter()
        .zip(reports)
        .map(|(db, point)| (db, point.errors as f64 / point.bits as f64))
        .collect();
    let pair = curve
        .windows(2)
        .find(|pair| pair[0].1 > TARGET_BER && pair[1].1 <= TARGET_BER)
        .unwrap_or_else(|| panic!("{modulation:?}: nothing brackets the target: {curve:?}"));
    let ((db_a, ber_a), (db_b, ber_b)) = (pair[0], pair[1]);
    assert!(
        ber_b > 0.0,
        "{modulation:?}: no errors at {db_b} dB, cannot interpolate"
    );
    let fraction = (ber_a.log10() - TARGET_BER.log10()) / (ber_a.log10() - ber_b.log10());
    db_a + fraction * (db_b - db_a)
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn awgn_sweep_meets_the_verification_thresholds() {
    let cases = [
        (Modulation::Bpsk, 0.0, 10.0, 7.90..=8.90),
        (Modulation::Qpsk, 0.0, 10.0, 7.90..=8.90),
        (Modulation::Qam16, 4.0, 14.0, 11.60..=12.80),
    ];
    for (modulation, start_db, stop_db, window) in cases {
        let db = crossing_db(modulation, start_db, stop_db);
        println!("{modulation:?}: 1e-4 crossing at {db:.3} dB");
        assert!(
            window.contains(&db),
            "{modulation:?}: crossing {db:.3} dB outside {window:?}"
        );
    }
}
