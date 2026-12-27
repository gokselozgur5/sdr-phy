use std::process::Command;

fn sweep(target: &str) -> Vec<String> {
    let args = "ber --seed 6000011172886632753 --mod bpsk --start 0 --stop 400 --step 400 --bits 64 --errors 200";
    let output = Command::new(env!("CARGO_BIN_EXE_sdr-cli"))
        .args(args.split_whitespace())
        .args(["--target", target])
        .output()
        .expect("spawn sdr-cli");
    assert!(output.status.success(), "{:?}", output.stderr);
    String::from_utf8(output.stdout)
        .expect("UTF-8 report")
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn reports_nominal_limits_for_known_and_zero_error_counts() {
    let lines = sweep("0.1");
    assert_eq!(lines.len(), 2);
    // Reference limits from the 0.975 standard normal quantile and 64 trials.
    let expected = [
        (
            "5",
            0.033_831_176_908_550,
            0.170_195_373_541_629,
            "unresolved",
        ),
        ("0", 0.0, 0.056_624_059_793, "below"),
    ];
    for (line, (errors, lower, upper, status)) in lines.iter().zip(expected) {
        let prefix = format!("6000011172886632753 bpsk {errors} 64 wilson95_nominal ");
        let values = line
            .strip_prefix(&prefix)
            .expect("measurement and interval label");
        let fields: Vec<_> = values.split_whitespace().collect();
        assert_eq!(fields.len(), 3);
        assert!((fields[0].parse::<f64>().unwrap() - lower).abs() < 1e-12);
        assert!((fields[1].parse::<f64>().unwrap() - upper).abs() < 1e-12);
        assert_eq!(fields[2], status);
    }
}

#[test]
fn treats_either_confidence_limit_as_unresolved() {
    let lines = sweep("0.1");
    let fields: Vec<_> = lines[0].split_whitespace().collect();
    for target in &fields[5..=6] {
        assert!(sweep(target)[0].ends_with(" unresolved"));
    }
}
