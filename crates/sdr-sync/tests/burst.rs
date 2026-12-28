//! Handoff from the coarse preamble estimate to fine carrier tracking.

use sdr_dsp::{Iq32, PhyError};
use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};
use sdr_sync::coarse::{estimate_coarse_frequency, radians_per_symbol, CoarseFrequencyError};
use std::f64::consts::FRAC_PI_4;

const PERIOD: usize = 16;
const PAYLOAD: usize = 64;
/// Carrier offset in radians per symbol, inside the estimator's pi / PERIOD.
const OFFSET: f64 = 0.15;
const TOLERANCE: f64 = 0.02;

fn costas() -> CostasLoop {
    CostasLoop::new(Psk::Qpsk, CostasGains::new(0.05, 0.001, 0.5).unwrap())
}

/// QPSK symbol `index % 4` at time `n`, rotated by the offset and `shift`.
fn symbol(index: usize, n: usize, shift: f64) -> Iq32 {
    let decision = (2 * (index % 4) + 1) as f64 * FRAC_PI_4;
    let (sin, cos) = (decision + OFFSET * n as f64 + shift).sin_cos();
    Iq32 {
        re: cos as f32,
        im: sin as f32,
    }
}

fn preamble() -> [Vec<Iq32>; 2] {
    [0, PERIOD].map(|start| (0..PERIOD).map(|k| symbol(3 * k, start + k, 0.0)).collect())
}

/// Seeds the loop, at one sample per symbol, only if the estimate succeeds.
fn hand_off(
    carrier: &mut CostasLoop,
    [first, second]: &[Vec<Iq32>; 2],
) -> Result<(), CoarseFrequencyError> {
    let cycles_per_sample = estimate_coarse_frequency(first, second, 0.5, 0.9)?;
    let radians = radians_per_symbol(cycles_per_sample, 1).unwrap();
    carrier.seed_frequency(radians).unwrap();
    Ok(())
}

#[test]
fn handoff_bounds_residual_offset_from_first_payload_symbol() {
    let (mut seeded, mut cold) = (costas(), costas());
    hand_off(&mut seeded, &preamble()).unwrap();
    for n in 0..PAYLOAD {
        let sample = symbol(n * 7 + n / 5, 2 * PERIOD + n, 0.4);
        seeded.track(sample);
        cold.track(sample);
        let residual = (seeded.frequency() - OFFSET).abs();
        assert!(residual <= TOLERANCE, "symbol {n}: {residual}");
        let unaided = (cold.frequency() - OFFSET).abs();
        assert!(unaided > TOLERANCE, "symbol {n}: {unaided}");
    }
}

#[test]
fn failed_estimate_keeps_seeded_frequency() {
    let mut carrier = costas();
    let f0: f64 = -0.1;
    carrier.seed_frequency(f0).unwrap();
    let [first, _] = preamble();
    let silent = vec![Iq32 { re: 0.0, im: 0.0 }; PERIOD];
    assert_eq!(
        hand_off(&mut carrier, &[first, silent]),
        Err(CoarseFrequencyError::InsufficientPower)
    );
    assert_eq!(carrier.frequency().to_bits(), f0.to_bits());
}

#[test]
fn rejected_seed_keeps_phase_and_frequency() {
    let (mut carrier, mut twin) = (costas(), costas());
    for n in 0..8 {
        carrier.track(symbol(n, n, 0.4));
        twin.track(symbol(n, n, 0.4));
    }
    let beyond = 0.5_f64.next_up();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, beyond, -beyond] {
        assert_eq!(
            carrier.seed_frequency(bad),
            Err(PhyError::InvalidParameter("frequency"))
        );
        assert_eq!(carrier.frequency().to_bits(), twin.frequency().to_bits());
    }
    // Equal corrected output shows that the phase was not disturbed.
    let next = symbol(0, 8, 0.4);
    let (got, want) = (carrier.track(next), twin.track(next));
    assert_eq!(got.re.to_bits(), want.re.to_bits());
    assert_eq!(got.im.to_bits(), want.im.to_bits());
}

#[test]
fn seed_accepts_the_frequency_limit() {
    let mut carrier = costas();
    for limit in [0.5, -0.5] {
        assert_eq!(carrier.seed_frequency(limit), Ok(()));
        assert_eq!(carrier.frequency(), limit);
    }
}
