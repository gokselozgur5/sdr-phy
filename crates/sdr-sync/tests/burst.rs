//! Handoff from the coarse preamble estimate to fine carrier tracking.

use sdr_dsp::{Iq32, PhyError};
use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};
use std::f64::consts::FRAC_PI_4;

/// Carrier offset in radians per symbol, inside the estimator's pi / PERIOD.
const OFFSET: f64 = 0.15;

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
