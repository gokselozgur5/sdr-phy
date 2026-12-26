use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use sdr_dsp::Iq32;
use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};

const ACQUIRE: usize = 512;

// The transmitted QPSK quadrant; a multiplicative hash keeps it aperiodic.
fn quadrant(index: usize) -> usize {
    ((index as u32).wrapping_mul(0x9e37_79b9) >> 30) as usize
}

fn point(angle: f64) -> Iq32 {
    let (sin, cos) = angle.sin_cos();
    Iq32 {
        re: cos as f32,
        im: sin as f32,
    }
}

#[test]
fn carrier_loop_acquires_the_transmitted_sequence() {
    let gains = CostasGains::new(0.22, 0.018, 0.2).unwrap();
    let mut pll = CostasLoop::new(Psk::Qpsk, gains);
    for index in 0..ACQUIRE {
        let symbol = FRAC_PI_4 + quadrant(index) as f64 * FRAC_PI_2;
        let output = pll.track(point(symbol + 0.3 + 0.05 * index as f64));
        if index >= ACQUIRE - 64 {
            let expected = point(symbol);
            let error = (output.re - expected.re).hypot(output.im - expected.im);
            assert!(error < 1e-3, "not locked at {index}: {error}");
        }
    }
}
