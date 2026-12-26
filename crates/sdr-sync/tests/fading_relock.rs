use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use sdr_dsp::Iq32;
use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};
use sdr_sync::mueller::MuellerMullerTiming;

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

const DELAY: f64 = 0.2;

// Linear pulses at one observation per symbol, delayed by a fixed fraction.
fn pulse(cursor: usize, phase: f64) -> f64 {
    let offset = phase - DELAY;
    let left = if offset < 0.0 {
        cursor - usize::from(cursor > 0)
    } else {
        cursor
    };
    bit(left) + offset.rem_euclid(1.0) * (bit(left + 1) - bit(left))
}

fn bit(index: usize) -> f64 {
    if quadrant(index) < 2 {
        1.0
    } else {
        -1.0
    }
}

#[test]
fn timing_loop_acquires_the_delayed_sequence() {
    let mut timing = MuellerMullerTiming::new(0.05, 0.0005).unwrap();
    for cursor in 0..ACQUIRE {
        let value = pulse(cursor, timing.fractional_phase());
        let decision = if value < 0.0 { -1.0 } else { 1.0 };
        assert_eq!(timing.push(point_real(value), point_real(decision)), 1);
        if cursor >= ACQUIRE - 64 {
            assert_eq!(decision, bit(cursor));
            assert!((timing.fractional_phase() - DELAY).abs() < 0.02);
        }
    }
}

#[test]
fn timing_loop_relocks_on_the_transmitted_symbols_after_zero_fades() {
    for gap in [1, 32, 256] {
        let mut timing = MuellerMullerTiming::new(0.05, 0.0005).unwrap();
        let resume = ACQUIRE + gap;
        let (mut cursor, mut skipped, mut relock) = (0, 0, 0);
        let (mut first_valid, mut peak) = (None, 0.0_f64);
        while cursor < resume + 512 {
            let faded = (ACQUIRE..resume).contains(&cursor);
            let value = if faded {
                0.0
            } else {
                pulse(cursor, timing.fractional_phase())
            };
            // A +1 decision for a zero is tolerated only in short fades like these.
            let decision: f64 = if value < 0.0 { -1.0 } else { 1.0 };
            let advance = timing.push(point_real(value), point_real(decision));
            let phase = timing.fractional_phase();
            assert!(phase.is_finite() && (0.0..1.0).contains(&phase));
            if faded {
                skipped += 1;
            } else if cursor >= ACQUIRE - 64 {
                let valid = decision == bit(cursor);
                if cursor < ACQUIRE {
                    assert!(valid && (phase - DELAY).abs() < 0.02, "no lock: {phase}");
                } else {
                    peak = peak.max((phase - DELAY).abs());
                    if valid {
                        first_valid.get_or_insert(cursor - resume);
                    } else {
                        relock = cursor - resume + 1;
                    }
                }
            }
            assert_eq!(advance, 1, "symbol slip at {cursor}");
            cursor += advance;
        }
        eprintln!("gap {gap}: skipped {skipped}, relock {relock}, first valid {first_valid:?}, peak timing error {peak:.3}");
        assert_eq!((skipped, relock, first_valid), (gap, 0, Some(0)));
        assert!((timing.fractional_phase() - DELAY).abs() < 0.02);
    }
}

#[test]
fn zero_decisions_keep_the_symbol_count_through_a_long_fade() {
    const GAP: usize = 1024;
    let mut timing = MuellerMullerTiming::new(0.05, 0.0005).unwrap();
    let (mut cursor, mut previous) = (0, None);
    for index in 0..ACQUIRE + GAP + 512 {
        let faded = (ACQUIRE..ACQUIRE + GAP).contains(&index);
        let phase = timing.fractional_phase();
        let symbol = (cursor as f64 + phase - DELAY).round() as i64;
        if index >= ACQUIRE {
            assert_eq!(previous, Some(symbol - 1), "slip at {index}");
        }
        previous = Some(symbol);
        let value = if faded { 0.0 } else { pulse(cursor, phase) };
        let decision = if faded {
            0.0
        } else if value < 0.0 {
            -1.0
        } else {
            1.0
        };
        cursor += timing.push(point_real(value), point_real(decision));
    }
    assert!((timing.fractional_phase() - DELAY).abs() < 0.02);
}

fn point_real(value: f64) -> Iq32 {
    Iq32 {
        re: value as f32,
        im: 0.0,
    }
}
