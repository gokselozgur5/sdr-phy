#![forbid(unsafe_code)]

use sdr_dsp::{Iq32, PhyError};
use sdr_mod::{ConstellationMapper, Psk, Qam16};

const TARGET_BER: f64 = 1e-4;

fn gaussian_tail(x: f64) -> f64 {
    // Integrate the standard normal density by the midpoint rule. The
    // omitted tail beyond x + 10 is negligible for nonnegative x.
    let step = 10.0 / 1024.0;
    let sum: f64 = (0..1024)
        .map(|i| {
            let z = x + (f64::from(i) + 0.5) * step;
            (-0.5 * z * z).exp()
        })
        .sum();
    sum * step / std::f64::consts::TAU.sqrt()
}

fn theory_crossing(scale: f64, weight: f64, mut low: f64, mut high: f64) -> f64 {
    // The documented coherent AWGN baselines are weight * Q(sqrt(scale * Eb/N0)).
    for _ in 0..40 {
        let mid = (low + high) * 0.5;
        if weight * gaussian_tail((scale * 10.0_f64.powf(mid / 10.0)).sqrt()) > TARGET_BER {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) * 0.5
}

#[test]
fn coherent_awgn_reference_matches_tabulated_values() {
    assert!((gaussian_tail(0.0) - 0.5).abs() < 1e-12);
    assert!((gaussian_tail(3.0) - 0.001_349_898).abs() < 1e-7);
    assert!((theory_crossing(2.0, 1.0, 0.0, 10.0) - 8.40).abs() < 0.01);
    assert!((theory_crossing(0.8, 0.75, 4.0, 14.0) - 12.20).abs() < 0.02);
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn open_unit(&mut self) -> f64 {
        // Midpoints of 52-bit bins exclude both endpoints exactly.
        ((self.next() >> 12) as f64 + 0.5) * (1.0 / (1_u64 << 52) as f64)
    }

    fn gaussian_pair(&mut self) -> (f64, f64) {
        let radius = (-2.0 * self.open_unit().ln()).sqrt();
        let (sin, cos) = (std::f64::consts::TAU * self.open_unit()).sin_cos();
        (radius * cos, radius * sin)
    }
}

#[test]
fn reference_noise_is_seeded_and_has_unit_power_per_component() {
    assert_eq!(SplitMix64(0).next(), 0xe220_a839_7b1d_cdaf);
    let mut noise = SplitMix64(0);
    let mut moments = [0.0; 5];
    for _ in 0..16_384 {
        let (i, q) = noise.gaussian_pair();
        for (sum, sample) in moments.iter_mut().zip([i, q, i * i, q * q, i * q]) {
            *sum += sample;
        }
    }
    for (sum, expected) in moments.into_iter().zip([0.0, 0.0, 1.0, 1.0, 0.0]) {
        assert!((sum / 16_384.0 - expected).abs() < 0.05);
    }
}

type Detector = fn(&[Iq32], f32, &mut [f32]) -> Result<usize, PhyError>;

fn transmit(
    mapper: &impl ConstellationMapper,
    detect: Detector,
    input: &[u8],
    variance: f32,
    noise: Iq32,
) -> (Iq32, [f32; 4]) {
    let mut samples = [Iq32::default()];
    let mut llrs = [0.0; 4];
    assert_eq!(mapper.map_bits(input, &mut samples), Ok(1), "{input:?}");
    samples[0].re += noise.re;
    samples[0].im += noise.im;
    assert_eq!(
        detect(&samples, variance, &mut llrs[..input.len()]),
        Ok(input.len()),
        "{input:?} {samples:?} with component variance {variance}"
    );
    assert!(
        llrs.iter().all(|llr| llr.is_finite()),
        "{input:?} {samples:?} produced {llrs:?} with component variance {variance}"
    );
    (samples[0], llrs)
}

#[test]
fn hard_decision_favors_zero_at_an_exact_tie() {
    let bpsk = Psk::Bpsk;
    let (_, llrs) = transmit(
        &bpsk,
        |s, v, l| Psk::Bpsk.demap_maxlog(s, v, l),
        &[0],
        0.5,
        Iq32 { re: -1.0, im: 0.0 },
    );
    assert_eq!(llrs[0].to_bits(), 0);
}

fn measure(mapper: &impl ConstellationMapper, detect: Detector, db: f64, seed: u64) -> (u32, u32) {
    let width = mapper.bits_per_symbol();
    let variance = 0.5 / (width as f64 * 10.0_f64.powf(db / 10.0));
    let sigma = variance.sqrt();
    let mut bits_rng = SplitMix64(seed);
    let mut noise_rng = SplitMix64(bits_rng.next());
    let (mut bits, mut errors) = (0, 0);
    let mut input = [0; 4];
    loop {
        let word = bits_rng.next();
        for (index, bit) in input[..width].iter_mut().enumerate() {
            *bit = ((word >> (63 - index)) & 1) as u8;
        }
        let input = &input[..width];
        let (i, q) = noise_rng.gaussian_pair();
        let noise = Iq32 {
            re: (i * sigma) as f32,
            im: (q * sigma) as f32,
        };
        let (sample, llrs) = transmit(mapper, detect, input, variance as f32, noise);
        for (&bit, &llr) in input.iter().zip(&llrs) {
            if bit != u8::from(llr < 0.0) {
                if errors == 0 {
                    eprintln!("{db:.2} dB, seed {seed:#018x}, first error at bit {bits}: input {input:?}, received {sample:?}, LLRs {:?}", &llrs[..width]);
                }
                errors += 1;
            }
            bits += 1;
            if errors == 200 || bits == 1_000_000 {
                return (errors, bits);
            }
        }
    }
}

#[test]
fn measurement_stops_at_error_limit() {
    let (errors, bits) = measure(
        &Psk::Bpsk,
        |s, v, l| Psk::Bpsk.demap_maxlog(s, v, l),
        0.0,
        0,
    );
    assert_eq!(errors, 200);
    assert!(bits < 1_000_000);
}

fn measured_crossing(points: &[(f64, f64)]) -> Option<f64> {
    if let Some(&(db, _)) = points.iter().find(|&&(_, ber)| ber == TARGET_BER) {
        return Some(db);
    }
    points.windows(2).find_map(|pair| {
        let (low_db, high_ber) = pair[0];
        let (high_db, low_ber) = pair[1];
        if high_ber <= TARGET_BER || low_ber >= TARGET_BER || low_ber <= 0.0 {
            return None;
        }
        // Interpolate linearly in dB versus log BER between measured points.
        let fraction = (TARGET_BER / high_ber).ln() / (low_ber / high_ber).ln();
        Some(low_db + fraction * (high_db - low_db))
    })
}

#[test]
fn crossing_requires_an_exact_hit_or_two_positive_bracketing_rates() {
    assert_eq!(measured_crossing(&[(8.0, TARGET_BER)]), Some(8.0));
    assert_eq!(measured_crossing(&[(8.0, 2e-4), (9.0, 0.0)]), None);
    assert_eq!(measured_crossing(&[(8.0, 2e-4), (9.0, 1.5e-4)]), None);
    let db = measured_crossing(&[(8.0, 2e-4), (9.0, 5e-5)]).unwrap();
    assert!((db - 8.5).abs() < 1e-12);
}

#[test]
fn measurement_stops_at_bit_limit_with_no_errors() {
    let result = measure(
        &Psk::Qpsk,
        |s, v, l| Psk::Qpsk.demap_maxlog(s, v, l),
        100.0,
        0,
    );
    assert_eq!(result, (0, 1_000_000));
}

fn check_sweep(
    mapper: &(impl ConstellationMapper + std::fmt::Debug),
    detect: Detector,
    start_db: u32,
    (scale, weight): (f64, f64),
    loss_limit_db: f64,
    max_db: f64,
) {
    const SEED: u64 = 0x5344_525f_5048_5931;
    eprintln!("{mapper:?} AWGN sweep");
    let points = std::array::from_fn::<_, 41, _>(|index| {
        let db = f64::from(start_db) + index as f64 * 0.25;
        let (errors, bits) = measure(mapper, detect, db, SEED);
        let ber = f64::from(errors) / f64::from(bits);
        eprintln!("{mapper:?} {db:.2} dB: {errors}/{bits} errors, BER {ber:.3e}");
        (db, ber)
    });
    let theory = theory_crossing(scale, weight, points[0].0, points[40].0);
    let measured = measured_crossing(&points).unwrap_or_else(|| {
        panic!("{mapper:?}: no positive measured bracket at BER {TARGET_BER:.0e}; theory {theory:.3} dB")
    });
    let loss = measured - theory;
    eprintln!(
        "{mapper:?} at BER {TARGET_BER:.0e}: measured {measured:.3} dB, theory {theory:.3} dB, loss {loss:+.3} dB"
    );
    assert!(
        loss.abs() < loss_limit_db && measured <= max_db,
        "{mapper:?}: measured {measured:.3} dB, loss {loss:+.3} dB, allowed deviation < {loss_limit_db} dB and crossing <= {max_db} dB"
    );
}

#[test]
fn coherent_psk_detection_tracks_awgn_theory() {
    for psk in [Psk::Bpsk, Psk::Qpsk] {
        let detect: Detector = match psk {
            Psk::Bpsk => |s, v, l| Psk::Bpsk.demap_maxlog(s, v, l),
            Psk::Qpsk => |s, v, l| Psk::Qpsk.demap_maxlog(s, v, l),
        };
        check_sweep(&psk, detect, 0, (2.0, 1.0), 0.5, 8.90);
    }
}

#[test]
fn coherent_gray_16qam_detection_tracks_awgn_theory() {
    check_sweep(
        &Qam16,
        |s, v, l| Qam16.demap_maxlog(s, v, l),
        4,
        (0.8, 0.75),
        0.6,
        12.80,
    );
}
