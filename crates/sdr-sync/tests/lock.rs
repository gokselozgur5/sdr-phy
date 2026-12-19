#![forbid(unsafe_code)]

use std::f64::consts::TAU;

use sdr_dsp::Iq32;

fn components(sample: Iq32) -> (f64, f64) {
    (f64::from(sample.re), f64::from(sample.im))
}

// An all-positive BPSK preamble repeats every lag. Eight symbols keep the
// correlation angle unambiguous for offsets strictly below 1/16 cycle/symbol.
fn coarse_frequency(preamble: &[Iq32]) -> f64 {
    const LAG: usize = 8;
    let (real, imag) = preamble.iter().zip(preamble.iter().skip(LAG)).fold(
        (0.0, 0.0),
        |(real, imag), (&early, &late)| {
            let (a, b) = components(early);
            let (c, d) = components(late);
            (real + a * c + b * d, imag + a * d - b * c)
        },
    );
    imag.atan2(real) / LAG as f64
}

#[test]
fn coarse_frequency_resolves_both_signs_near_alias_boundary() {
    for cycles in [-0.062, 0.0, 0.062] {
        let expected = cycles * TAU;
        let preamble: [Iq32; 96] = std::array::from_fn(|index| {
            let (sin, cos) = (0.37 + expected * index as f64).sin_cos();
            Iq32 {
                re: cos as f32,
                im: sin as f32,
            }
        });
        let actual = coarse_frequency(&preamble);
        assert!(
            (actual - expected).abs() < 1e-8,
            "CFO {cycles:+} cycles/symbol: expected {expected}, measured {actual} rad/symbol"
        );
    }
}

// The output/input rotation exposes the correction applied to this symbol.
// Its angle cancels the instantaneous input phase, including noise and data.
fn residual(input: Iq32, output: Iq32, reference_phase: f64) -> (f64, bool) {
    let (a, b) = components(input);
    let (c, d) = components(output);
    let phase = reference_phase + (a * d - b * c).atan2(a * c + b * d);
    let (sin, cos) = (2.0 * phase).sin_cos();
    (0.5 * sin.atan2(cos), phase.cos().is_sign_negative())
}

#[test]
fn residual_preserves_bpsk_ambiguity_for_slip_detection() {
    use std::f64::consts::PI;

    let input = Iq32 { re: -0.8, im: 0.2 };
    for offset in [0.0, PI, TAU] {
        let (error, inverted) = residual(input, input, offset - 0.03);
        assert!((error + 0.03).abs() < 1e-12, "phase offset {offset}");
        assert_eq!(inverted, offset == PI, "phase offset {offset}");
    }
}

const PREAMBLE: usize = 96;
const SEED: u64 = 0x5344_525F_5048_5931;

struct Noise(u64);

impl Noise {
    fn uniform(&mut self) -> f64 {
        // SplitMix64 with 52 bits mapped strictly inside the unit interval.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (((bits ^ (bits >> 31)) >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
    }

    fn sample(&mut self, symbol: f64, phase: f64) -> Iq32 {
        // Box-Muller yields independent quadratures. Unit symbol power gives
        // complex noise power 10^(-12/10), shared equally between I and Q.
        let radius = (-10_f64.powf(-1.2) * self.uniform().ln()).sqrt();
        let (noise_q, noise_i) = (TAU * self.uniform()).sin_cos();
        let (sin, cos) = phase.sin_cos();
        Iq32 {
            re: (symbol * cos + radius * noise_i) as f32,
            im: (symbol * sin + radius * noise_q) as f32,
        }
    }
}

fn received_preamble(noise: &mut Noise, frequency: f64) -> [Iq32; PREAMBLE] {
    std::array::from_fn(|index| noise.sample(1.0, index as f64 * frequency))
}

#[test]
fn noisy_preamble_preserves_cfo_sign() {
    for cycles in [-0.05, 0.05] {
        let estimate = coarse_frequency(&received_preamble(&mut Noise(SEED), TAU * cycles));
        assert_eq!(
            estimate.signum(),
            cycles.signum(),
            "CFO {cycles:+} cycles/symbol, seed {SEED:#018x}, estimate {estimate} rad/symbol"
        );
    }
}

const PHASE_STEP: f64 = std::f64::consts::FRAC_PI_4;

fn track_burst(
    cycles: f64,
    gains: sdr_sync::carrier::CostasGains,
    step_index: usize,
) -> impl Iterator<Item = (usize, f64, bool)> {
    use sdr_sync::carrier::{CostasLoop, Psk};

    let mut noise = Noise(SEED);
    let frequency = TAU * cycles;
    let coarse = coarse_frequency(&received_preamble(&mut noise, frequency));
    let mut pll = CostasLoop::new(Psk::Bpsk, gains);
    (PREAMBLE..).map(move |index| {
        let phase_step = if index >= step_index { PHASE_STEP } else { 0.0 };
        let phase = index as f64 * frequency + phase_step;
        let symbol = if index % 2 == 0 { 1.0 } else { -1.0 };
        let (re, im) = components(noise.sample(symbol, phase));
        let correction = index as f64 * coarse;
        let (sin, cos) = correction.sin_cos();
        let input = Iq32 {
            re: (re * cos + im * sin) as f32,
            im: (im * cos - re * sin) as f32,
        };
        let (error, inverted) = residual(input, pll.track(input), phase - correction);
        (index + 1, error, inverted)
    })
}

#[test]
fn tracking_starts_with_the_full_phase_step_at_zero_cfo() -> Result<(), sdr_dsp::PhyError> {
    // Even at zero injected CFO, the noisy preamble perturbs its estimate.
    let coarse = coarse_frequency(&received_preamble(&mut Noise(SEED), 0.0));
    let gains = sdr_sync::carrier::CostasGains::new(0.05, 0.0005, 0.1)?;
    let (tick, error, inverted) = track_burst(0.0, gains, PREAMBLE).next().unwrap();
    let phase = PHASE_STEP - PREAMBLE as f64 * coarse;
    let recovered = error + if inverted { TAU / 2.0 } else { 0.0 };
    assert_eq!(tick, PREAMBLE + 1);
    assert!((recovered - phase).sin().abs() < 1e-12, "symbol {tick}");
    Ok(())
}

#[test]
fn locks_for_both_cfo_signs_at_12_db() -> Result<(), sdr_dsp::PhyError> {
    const DEADLINE: usize = 250;
    const SUSTAINED: usize = 32;
    const WARMUP: usize = 512;
    const JITTER_SYMBOLS: usize = 4096;

    // Fixed gains use the same bandwidth and frequency limit for both signs.
    let gains = sdr_sync::carrier::CostasGains::new(0.05, 0.0005, 0.1)?;
    for cycles in [-0.05, 0.05] {
        let mut consecutive = 0;
        let mut lock = None;
        let mut branch = None;
        let mut squared_error = 0.0;
        let mut jitter_samples = 0_usize;
        for (tick, error, inverted) in
            track_burst(cycles, gains, PREAMBLE).take(WARMUP + JITTER_SYMBOLS - PREAMBLE)
        {
            let case = || format!("CFO {cycles:+} cycles/symbol, seed {SEED:#018x}, symbol {tick}");
            assert!(error.is_finite(), "{}: nonfinite residual", case());
            if let Some((locked_at, locked_branch)) = lock {
                assert_eq!(
                    inverted,
                    locked_branch,
                    "{}: cycle slip after lock at symbol {locked_at}",
                    case()
                );
            } else {
                // Declare lock on the last of 32 consecutive symbols within
                // 10 degrees of the same BPSK phase branch.
                if error.abs() > 10_f64.to_radians() {
                    consecutive = 0;
                } else {
                    consecutive = if branch == Some(inverted) {
                        consecutive + 1
                    } else {
                        1
                    };
                }
                branch = Some(inverted);
                if consecutive == SUSTAINED {
                    lock = Some((tick, inverted));
                }
            }
            if tick == DEADLINE {
                assert!(
                    lock.is_some(),
                    "{}: no sustained lock, streak {consecutive}, residual {:.3} degrees",
                    case(),
                    error.to_degrees()
                );
            }
            // Leave a settling interval between acquisition and measurement.
            if tick > WARMUP {
                squared_error += error * error;
                jitter_samples += 1;
            }
        }
        let (lock_tick, _) = lock.expect("lock was required at the deadline");
        assert_eq!(
            jitter_samples, JITTER_SYMBOLS,
            "CFO {cycles:+} cycles/symbol, seed {SEED:#018x}: jitter sample count"
        );
        let rms = (squared_error / jitter_samples as f64).sqrt().to_degrees();
        let result = format!(
            "CFO {cycles:+} cycles/symbol, seed {SEED:#018x}, lock at symbol {lock_tick}, RMS {rms:.3} degrees over {jitter_samples} samples"
        );
        eprintln!("{result}");
        assert!(rms < 2.5, "{result} exceeds the residual jitter limit");
    }
    Ok(())
}

#[test]
fn reacquires_after_phase_step_for_both_cfo_signs_at_12_db() -> Result<(), sdr_dsp::PhyError> {
    const STEP_INDEX: usize = 512;
    const SUSTAINED: usize = 32;
    const DEADLINE: usize = 250;
    const SETTLING: usize = 512;
    const JITTER_SYMBOLS: usize = 4096;

    let gains = sdr_sync::carrier::CostasGains::new(0.05, 0.0005, 0.1)?;
    for cycles in [-0.05, 0.05] {
        let mut locked_branch = None;
        let mut consecutive = 0;
        let mut lock = None;
        let mut squared_error = 0.0;
        let mut jitter_samples = 0_usize;
        // Verify the final 32 prefix symbols, then keep tracking on the same
        // phase branch. The first stepped symbol has elapsed time one.
        for (tick, error, inverted) in track_burst(cycles, gains, STEP_INDEX)
            .take(STEP_INDEX + SETTLING + JITTER_SYMBOLS - PREAMBLE)
            .skip(STEP_INDEX - SUSTAINED - PREAMBLE)
        {
            let case = || format!("CFO {cycles:+}, seed {SEED:#018x}, symbol {tick}");
            assert!(error.is_finite(), "{}: nonfinite residual", case());
            let branch = *locked_branch.get_or_insert(inverted);
            assert_eq!(inverted, branch, "{}: cycle slip", case());
            let within_lock = error.abs() <= 10_f64.to_radians();
            if tick <= STEP_INDEX {
                let degrees = error.to_degrees();
                assert!(within_lock, "{}: prefix error {degrees:.3} deg", case());
                continue;
            }
            let elapsed = tick - STEP_INDEX;
            assert!(elapsed != 1 || !within_lock, "{}: no phase step", case());
            consecutive = if within_lock { consecutive + 1 } else { 0 };
            if consecutive == SUSTAINED {
                lock.get_or_insert(elapsed);
            }
            assert!(elapsed != DEADLINE || lock.is_some(), "{}: no lock", case());
            if elapsed > SETTLING {
                squared_error += error * error;
                jitter_samples += 1;
            }
        }
        let elapsed = lock.expect("reacquisition was required at the deadline");
        assert_eq!(
            jitter_samples, JITTER_SYMBOLS,
            "CFO {cycles:+} cycles/symbol, seed {SEED:#018x}: jitter sample count"
        );
        let rms = (squared_error / jitter_samples as f64).sqrt().to_degrees();
        let result = format!("CFO {cycles:+} cycles/symbol, seed {SEED:#018x}, reacquired after {elapsed} symbols, RMS {rms:.3} degrees over {jitter_samples} samples");
        eprintln!("{result}");
        assert!(rms < 2.5, "{result} exceeds the residual jitter limit");
    }
    Ok(())
}
