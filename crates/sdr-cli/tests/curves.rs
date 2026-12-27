use sdr_channel::noise::AwgnChannel;
use sdr_channel::random::RandomSource;
use sdr_cli::ber::{measure_awgn_chunk, open_point, BerError, Modulation};
use sdr_dsp::{DspBlock, Iq32};
use sdr_mod::Psk;
use std::process::Command;

const SEED: u64 = 0x5344_525F_5048_5931;
const GOLDEN_BPSK: &[u8] = b"6000011172886632753 bpsk 5 64\n6000011172886632753 bpsk 4 64\n";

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

fn first_mismatch(actual: &[u8], expected: &[u8]) -> Option<usize> {
    let shared = actual.len().min(expected.len());
    (0..shared)
        .find(|&index| actual[index] != expected[index])
        .or_else(|| (actual.len() != expected.len()).then_some(shared))
}

#[test]
fn fixed_seed_error_counts_and_curve_bytes_match_across_targets() {
    assert_eq!(usize::BITS, 64, "REQ-021 covers 64-bit targets");
    let first = cli_curve("bpsk", "0", "2", "2");
    let second = cli_curve("bpsk", "0", "2", "2");
    if let Some(index) = first_mismatch(&first, GOLDEN_BPSK) {
        panic!("golden curve first differing byte {index}");
    }
    if let Some(index) = first_mismatch(&second, &first) {
        panic!("repeat curve first differing byte {index}");
    }
    let points = parse_curve(&first);
    assert_eq!(
        (points[0].2, points[1].2, points[0].3, points[1].3),
        (5, 4, 64, 64)
    );
}

fn fill_bits(rng: &mut RandomSource, bits: &mut [u8]) {
    let mut index = 0;
    while index < bits.len() {
        let word = rng.next_u64();
        for shift in 0..64 {
            if index == bits.len() {
                break;
            }
            bits[index] = ((word >> (63 - shift)) & 1) as u8;
            index += 1;
        }
    }
}

fn noise_power(width: usize, ebn0_db: f64) -> f32 {
    (1.0 / (width as f64 * 10.0_f64.powf(ebn0_db / 10.0))) as f32
}

#[test]
fn independent_payload_fill_and_noise_power_are_deterministic() {
    let mut first = [0_u8; 8];
    let mut second = [0_u8; 8];
    fill_bits(&mut RandomSource::new(SEED), &mut first);
    fill_bits(&mut RandomSource::new(SEED), &mut second);
    assert_eq!(first, second);
    assert!(first.iter().all(|&bit| bit <= 1));
    assert_eq!(noise_power(1, 0.0), 1.0);
}

fn reference_noise_seed(seed: u64) -> u64 {
    let mut z = seed ^ 0x6E6F_6973_6500_0001;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn reference_bpsk_point(
    ebn0_db: f64,
    fill_symbols: usize,
    process_symbols: usize,
) -> (u64, Vec<u8>) {
    let power = noise_power(1, ebn0_db);
    let variance = (0.5 * f64::from(power)).max(f64::from(f32::MIN_POSITIVE)) as f32;
    let mut bits_rng = RandomSource::new(SEED);
    let mut channel = AwgnChannel::new(reference_noise_seed(SEED), power).expect("awgn");
    let mut payload = Vec::new();
    while payload.len() < 64 {
        let start = payload.len();
        payload.resize(start + (64 - start).min(fill_symbols), 0);
        fill_bits(&mut bits_rng, &mut payload[start..]);
    }
    let mut symbols = vec![Iq32::default(); payload.len()];
    Psk::Bpsk.map_bits(&payload, &mut symbols).expect("map");
    let mut noisy = vec![Iq32::default(); symbols.len()];
    let mut offset = 0;
    while offset < symbols.len() {
        let end = (offset + process_symbols).min(symbols.len());
        channel
            .process(&symbols[offset..end], &mut noisy[offset..end])
            .expect("awgn process");
        offset = end;
    }
    let mut llrs = vec![0.0; payload.len()];
    Psk::Bpsk
        .demap_maxlog(&noisy, variance, &mut llrs)
        .expect("demap");
    let decided: Vec<u8> = llrs.iter().map(|llr| u8::from(*llr < 0.0)).collect();
    let errors = payload
        .iter()
        .zip(&decided)
        .filter(|(tx, rx)| tx != rx)
        .count() as u64;
    (errors, decided)
}

#[test]
fn independent_bpsk_error_counts_match_cli_curve_points() {
    let points = parse_curve(&cli_curve("bpsk", "0", "2", "2"));
    assert_eq!(reference_bpsk_point(0.0, 32, 32).0, points[0].2);
    assert_eq!(reference_bpsk_point(2.0, 32, 32).0, points[1].2);
}

fn first_sample_mismatch(actual: &[u8], expected: &[u8]) -> Option<usize> {
    actual
        .iter()
        .zip(expected)
        .position(|(left, right)| left != right)
}

#[test]
fn varied_chunk_size_reports_the_first_differing_sample_or_sweep_point() {
    let cli = cli_curve("bpsk", "0", "2", "2");
    let mut rebuilt = Vec::new();
    for ebn0_db in [0.0, 2.0] {
        let (base_errors, baseline) = reference_bpsk_point(ebn0_db, 32, 32);
        for chunk in [1_usize, 8, 16, 32] {
            let (errors, decided) = reference_bpsk_point(ebn0_db, 32, chunk);
            if let Some(sample) = first_sample_mismatch(&decided, &baseline) {
                panic!("sweep {ebn0_db} dB chunk {chunk} first differing sample {sample}");
            }
            assert_eq!(errors, base_errors, "sweep {ebn0_db} dB chunk {chunk}");
        }
        rebuilt.extend_from_slice(format!("{SEED} bpsk {base_errors} 64\n").as_bytes());
    }
    if let Some(byte) = first_mismatch(&rebuilt, &cli) {
        panic!("canonical curve first differing byte {byte}");
    }
}

#[test]
fn oversize_chunk_is_an_error() {
    let refused = Err(BerError::InvalidParameter("chunk_bits"));
    let run = |modulation, chunk_bits| {
        let (mut bits, mut channel, variance) = open_point(SEED, modulation, 6.0).expect("point");
        let result = measure_awgn_chunk(modulation, &mut bits, &mut channel, variance, chunk_bits);
        (result, bits.next_u64())
    };
    assert_eq!(run(Modulation::Qam16, 129).0, refused);
    let (result, next) = run(Modulation::Bpsk, 33);
    assert_eq!(result, refused);
    assert_eq!(next, RandomSource::new(SEED).next_u64());
    assert!(run(Modulation::Qam16, 128).0.is_ok());
}

#[test]
fn partial_symbol_chunk_is_an_error() {
    let run = |modulation, chunk_bits| {
        let (mut bits, mut channel, variance) = open_point(SEED, modulation, 6.0).expect("point");
        let result = measure_awgn_chunk(modulation, &mut bits, &mut channel, variance, chunk_bits);
        (result, bits.next_u64())
    };
    for (modulation, chunk_bits) in [(Modulation::Qam16, 6), (Modulation::Qpsk, 3)] {
        let (result, next) = run(modulation, chunk_bits);
        assert_eq!(result, Err(BerError::InvalidParameter("chunk_bits")));
        assert_eq!(next, RandomSource::new(SEED).next_u64());
    }
}
