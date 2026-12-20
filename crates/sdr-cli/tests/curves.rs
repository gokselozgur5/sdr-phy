use std::process::Command;

const SEED: u64 = 0x5344_525F_5048_5931;

fn cli_curve(modulation: &str, start: &str, stop: &str, step: &str) -> Vec<u8> {
    let seed = SEED.to_string();
    let output = Command::new(env!("CARGO_BIN_EXE_sdr-cli"))
        .args([
            "ber", "--seed", &seed, "--mod", modulation, "--start", start, "--stop", stop,
            "--step", step, "--bits", "64", "--errors", "200",
        ])
        .output()
        .expect("spawn sdr-cli");
    assert!(output.status.success(), "{:?}", output.stderr);
    output.stdout
}

fn parse_curve(bytes: &[u8]) -> Vec<(u64, String, u64, u64)> {
    std::str::from_utf8(bytes)
        .expect("curve utf8")
        .lines()
        .map(|line| {
            let fields: Vec<&str> = line.split(' ').collect();
            assert_eq!(fields.len(), 4, "curve fields: {line}");
            (
                fields[0].parse().expect("seed"),
                fields[1].to_string(),
                fields[2].parse().expect("errors"),
                fields[3].parse().expect("bits"),
            )
        })
        .collect()
}

#[test]
fn cli_curve_reports_parse_as_seed_modulation_errors_and_bits() {
    let bytes = cli_curve("bpsk", "0", "2", "2");
    let points = parse_curve(&bytes);
    assert_eq!(points.len(), 2);
    assert_eq!(points[0], (SEED, "bpsk".to_string(), points[0].2, 64));
}
