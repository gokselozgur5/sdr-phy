use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use sdr_dsp::Iq32;
use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};

const ACQUIRE: usize = 512;
const RESUME: usize = 256;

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
fn carrier_loop_keeps_its_estimate_across_exact_zero_fades() {
    const OFFSET: f64 = 0.05;
    let symbol = |index| FRAC_PI_4 + quadrant(index) as f64 * FRAC_PI_2;
    for gap in [1, 32, 256] {
        let gains = CostasGains::new(0.22, 0.018, 0.2).unwrap();
        let mut pll = CostasLoop::new(Psk::Qpsk, gains);
        let (mut skipped, mut first_valid, mut relock) = (0, None, 0);
        let mut held = 0.0;
        for index in 0..ACQUIRE + gap + RESUME {
            let faded = (ACQUIRE..ACQUIRE + gap).contains(&index);
            let received = if faded {
                Iq32::default()
            } else {
                point(symbol(index) + 0.3 + OFFSET * index as f64)
            };
            let output = pll.track(received);
            assert!(output.re.is_finite() && output.im.is_finite() && pll.frequency().is_finite());
            if faded {
                assert_eq!(output, Iq32::default());
                assert_eq!(pll.frequency(), held, "gap {gap} moved the estimate");
                skipped += 1;
                continue;
            }
            held = pll.frequency();
            let expected = point(symbol(index));
            let error = (output.re - expected.re).hypot(output.im - expected.im);
            if index >= ACQUIRE {
                let after = index - ACQUIRE - gap;
                // Tight enough to catch a phase kick that would not yet flip a decision.
                if error < 1e-3 {
                    first_valid.get_or_insert(after);
                } else {
                    relock = after + 1;
                }
            } else if index >= ACQUIRE - 64 {
                assert!(error < 1e-3, "not locked before the fade: {error}");
            }
        }
        eprintln!("gap {gap}: skipped {skipped}, relock {relock}, first valid {first_valid:?}");
        assert_eq!((skipped, relock, first_valid), (gap, 0, Some(0)));
    }
}
