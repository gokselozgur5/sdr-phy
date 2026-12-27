//! Chirp packet error rate at the SF7 and SF12 sensitivity endpoints.
//!
//! SNR is signal power over noise power in the full 125 kHz sample bandwidth.
//! Chips have unit amplitude, so the complex noise variance is `10^(-SNR/10)`.

use core::f64::consts::TAU;
use sdr_dsp::Iq32;
use sdr_mod::{Chirp, ChirpDemodulator};

const SYMBOLS: [u16; 8] = [0, 1, 17, 64, 99, 127, 42, 85];

/// SplitMix64: a small fixed-seed generator for reproducible noise.
struct Noise(u64);

impl Noise {
    /// Uniform value in `(0, 1]`, so its logarithm is finite.
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (((z ^ (z >> 31)) >> 11) + 1) as f64 / (1u64 << 53) as f64
    }

    /// Box-Muller circular Gaussian with `E[|n|^2] = variance`.
    fn sample(&mut self, variance: f64) -> Iq32 {
        let radius = (-variance * self.uniform().ln()).sqrt();
        let (sin, cos) = (TAU * self.uniform()).sin_cos();
        Iq32 {
            re: (radius * cos) as f32,
            im: (radius * sin) as f32,
        }
    }
}

fn noise_variance(snr_db: f64) -> f64 {
    10f64.powf(-snr_db / 10.0)
}

/// Counts packets with any wrong symbol; also returns the measured noise power.
fn packet_errors(sf: u8, snr_db: f64, trials: u32) -> (u32, f64) {
    let chirp = Chirp::new(sf, 125_000.0).unwrap();
    let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
    let chips = chirp.chips_per_symbol();
    let sent = SYMBOLS.map(|symbol| symbol * (chips / 128) as u16);
    let mut clean = vec![Iq32::default(); SYMBOLS.len() * chips];
    chirp.modulate(&sent, &mut clean).unwrap();
    let mut received = clean.clone();
    let mut scratch = vec![Iq32::default(); 2 * chips];
    let mut noise = Noise(u64::from(sf));
    let (mut errors, mut energy, mut first) = (0, 0.0, None);
    for trial in 0..trials {
        for (out, &chip) in received.iter_mut().zip(&clean) {
            let n = noise.sample(noise_variance(snr_db));
            energy += f64::from(n.norm_sqr());
            *out = Iq32 {
                re: chip.re + n.re,
                im: chip.im + n.im,
            };
        }
        let mut decoded = [0; SYMBOLS.len()];
        demodulator
            .demodulate(&received, &mut scratch, &mut decoded)
            .unwrap();
        if decoded != sent {
            errors += 1;
            first.get_or_insert(trial);
        }
    }
    println!("SF{sf} at {snr_db} dB: {errors}/{trials} packet errors, first failing {first:?}");
    let samples = f64::from(trials) * clean.len() as f64;
    (errors, energy / samples)
}

#[test]
fn noise_power_is_referred_to_the_full_sample_bandwidth() {
    let mut noise = Noise(54);
    let variance = noise_variance(-7.5);
    let count = 1 << 16;
    let power: f64 = (0..count)
        .map(|_| f64::from(noise.sample(variance).norm_sqr()))
        .sum::<f64>()
        / f64::from(count);
    assert!((power / 5.62 - 1.0).abs() < 0.05, "noise power {power}");
}

#[test]
fn sf7_meets_one_percent_packet_errors_at_minus_7_5_db() {
    let (errors, power) = packet_errors(7, -7.5, 1000);
    assert!((power / 5.62 - 1.0).abs() < 0.05, "noise power {power}");
    assert!(errors < 10, "{errors}/1000 packet errors");
}

#[test]
fn harness_reports_errors_when_noise_is_20_db_stronger() {
    let (errors, _) = packet_errors(7, -27.5, 300);
    assert!(errors > 0, "noise did not reach the demodulator");
}

#[test]
fn sf12_meets_one_percent_packet_errors_at_minus_20_db() {
    let (errors, power) = packet_errors(12, -20.0, 300);
    assert!((power / 100.0 - 1.0).abs() < 0.05, "noise power {power}");
    assert!(errors < 3, "{errors}/300 packet errors");
}

#[test]
fn packet_errors_do_not_increase_with_spreading_factor() {
    let counts: Vec<u32> = (7..=12).map(|sf| packet_errors(sf, -12.0, 300).0).collect();
    assert!(counts[0] > 0, "common SNR cannot order the factors");
    assert!(
        counts.windows(2).all(|pair| pair[0] >= pair[1]),
        "SF7 to SF12 error counts {counts:?}"
    );
}
