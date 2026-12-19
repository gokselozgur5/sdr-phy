#![forbid(unsafe_code)]

use std::f64::consts::{PI, TAU};

const SEED: u64 = 0x5344_525F_5048_5931;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        // SplitMix64 with independent initial states for data and noise.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        bits ^ (bits >> 31)
    }

    fn uniform(&mut self) -> f64 {
        // Midpoints of 2^52 equal intervals exclude both endpoints.
        ((self.next() >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
    }

    fn gaussian_pair(&mut self) -> (f64, f64) {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let (sin, cos) = (TAU * self.uniform()).sin_cos();
        (radius * cos, radius * sin)
    }
}

fn raised_cosine(t: f64) -> f64 {
    const ROLLOFF: f64 = 0.35;
    let twice_rolloff_time = 2.0 * ROLLOFF * t;
    if t == 0.0 {
        1.0
    } else if (twice_rolloff_time.abs() - 1.0).abs() < 1e-12 {
        ROLLOFF * (PI / (2.0 * ROLLOFF)).sin() / 2.0
    } else {
        (PI * t).sin() / (PI * t) * (PI * ROLLOFF * t).cos() / (1.0 - twice_rolloff_time.powi(2))
    }
}

#[test]
fn matched_pulse_handles_center_nyquist_zeros_and_singularities() {
    assert_eq!(raised_cosine(0.0), 1.0);
    assert!(raised_cosine(1.0).abs() < 1e-14);
    let t = 1.0 / 0.7;
    assert!((raised_cosine(-t) - raised_cosine(t + 1e-7)).abs() < 1e-7);
    assert!(Random(SEED).gaussian_pair().0.is_finite());
}

fn clock_time(index: f64, samples_per_symbol: usize, ppm: i32) -> f64 {
    // Input index 1 is the nominal first interpolation point for both loops.
    0.45 + (index - 1.0) / (samples_per_symbol as f64 * (1.0 + f64::from(ppm) * 1e-6))
}

#[test]
fn sample_clock_starts_late_and_preserves_drift_direction() {
    assert_eq!(clock_time(1.0, 2, 200), 0.45);
    assert!(clock_time(201.0, 2, 200) < 100.45);
    assert!(clock_time(201.0, 2, -200) > 100.45);

    let mut positions: Vec<_> = (0..SYMBOLS + 2).map(|j| 2.0 * j as f64).collect();
    positions[0] = 1.0;
    positions[4] += 1.0;
    let errors = fitted_errors(&positions, 0, 2).expect("valid increasing positions");
    assert_eq!(errors[0], 0.45);
    assert_eq!(errors[1], clock_time(2.0, 2, 0) - 1.0);
    assert_eq!(errors[2], clock_time(4.0, 2, 0) - 2.0);
    assert!(errors[3] > clock_time(6.0, 2, 0) - 3.0);
}

const SYMBOLS: usize = 4096;
const PULSE_SPAN: usize = 12;

fn waveform(samples_per_symbol: usize, ppm: i32, seed: u64) -> Vec<sdr_dsp::Iq32> {
    use sdr_dsp::Iq32;

    let mut data = Random(seed);
    let mut noise = Random(!seed);
    let component = std::f64::consts::FRAC_1_SQRT_2;
    let mut sign = || {
        if data.next() >> 63 == 0 {
            -component
        } else {
            component
        }
    };
    let symbols: Vec<_> = (0..2 * SYMBOLS + 2 * PULSE_SPAN + 4)
        .map(|_| (sign(), sign()))
        .collect();
    // Evaluate the zero-delay matched response directly, with guard symbols on both sides.
    // Unit symbol energy and complex noise power 10^(-12/10) give 12 dB Es/N0
    // at the symbol center. Noise samples are independent at the interpolator input.
    let sigma = (0.5 * 10_f64.powf(-12.0 / 10.0)).sqrt();
    (0..3 * samples_per_symbol * SYMBOLS / 2)
        .map(|index| {
            let t = (PULSE_SPAN + 1) as f64 + clock_time(index as f64, samples_per_symbol, ppm);
            let center = t.round() as usize;
            let mut re = 0.0;
            let mut im = 0.0;
            let start = center - PULSE_SPAN;
            for (offset, &(i, q)) in symbols[start..=center + PULSE_SPAN].iter().enumerate() {
                let weight = raised_cosine(t - (start + offset) as f64);
                re += i * weight;
                im += q * weight;
            }
            let (i, q) = noise.gaussian_pair();
            Iq32 {
                re: (re + sigma * i) as f32,
                im: (im + sigma * q) as f32,
            }
        })
        .collect()
}

const DEADLINE: usize = 300;
const LOCK_WINDOW: usize = 64;
const MAX_RMS: f64 = 0.04;

fn rms(errors: &[f64]) -> f64 {
    (errors.iter().map(|error| error.powi(2)).sum::<f64>() / errors.len() as f64).sqrt()
}

// Measure the constant-rate clock estimate with bounded lookahead.
fn fitted_errors(
    raw_positions: &[f64],
    ppm: i32,
    lookahead: usize,
) -> Result<Vec<f64>, sdr_dsp::PhyError> {
    use sdr_dsp::PhyError;
    use sdr_sync::acquisition::LinearSymbolClock;

    let required = SYMBOLS + lookahead;
    if raw_positions.len() < required {
        return Err(PhyError::BufferTooSmall {
            required,
            provided: raw_positions.len(),
        });
    }

    let mut fit = LinearSymbolClock::default();
    let mut errors = Vec::with_capacity(SYMBOLS);
    errors.push(clock_time(raw_positions[0], 2, ppm));
    let mut next = 1;
    for symbol in 1..SYMBOLS {
        let end = symbol + (symbol - 1).min(lookahead);
        for &position in &raw_positions[next..=end] {
            fit.push(position)?;
        }
        next = end + 1;
        let position = fit
            .position_at(symbol)
            .ok_or(PhyError::InvalidParameter("clock estimate"))?;
        errors.push(clock_time(position, 2, ppm) - symbol as f64);
    }
    Ok(errors)
}

fn certify(name: &str, ppm: i32, seed: u64, errors: &[f64], filter_latency: usize) {
    let case = format!("{name}, {ppm:+} ppm, seed {seed:#018x}");
    assert_eq!(errors.len(), SYMBOLS, "{case}: incomplete timing trace");
    assert_eq!(errors[0], 0.45, "{case}: initial timing offset");
    // Count the final observation of the first sustained qualifying window.
    let bad_window = |window: &[f64]| {
        let value = rms(window);
        !value.is_finite() || value >= MAX_RMS
    };
    let convergence = match errors.windows(LOCK_WINDOW).rposition(bad_window) {
        None => Some(LOCK_WINDOW),
        Some(last) if last + LOCK_WINDOW < errors.len() => Some(last + LOCK_WINDOW + 1),
        Some(_) => None,
    };
    let steady = rms(&errors[DEADLINE..]);
    let first_bad_window = errors
        .windows(LOCK_WINDOW)
        .enumerate()
        .skip(DEADLINE - LOCK_WINDOW)
        .find(|(_, window)| bad_window(window))
        .map(|(start, window)| (start + LOCK_WINDOW - 1, rms(window)));
    let worst_rolling = errors[DEADLINE - LOCK_WINDOW..]
        .windows(LOCK_WINDOW)
        .map(rms)
        .fold(0.0, f64::max);
    let first_slip = errors
        .iter()
        .copied()
        .enumerate()
        .skip(DEADLINE)
        .find(|(_, error)| !error.is_finite() || error.abs() >= 0.5);
    let report = format!(
        "{case}: convergence={convergence:?} observations, filter latency={filter_latency} symbols, \
         steady RMS={steady:.6} T, worst rolling RMS after {DEADLINE}={worst_rolling:.6} T, \
         first failing window (end index, RMS)={first_bad_window:?}, \
         first half-symbol excursion (index, error)={first_slip:?}"
    );
    eprintln!("{report}");
    assert!(
        convergence.is_some_and(|count| count + filter_latency <= DEADLINE)
            && steady < MAX_RMS
            && first_slip.is_none(),
        "{report}"
    );
}

fn gardner_pull_in(ppm: i32, seed: u64) -> Result<(), sdr_dsp::PhyError> {
    use sdr_dsp::{DspBlock, Fir, Iq32};
    use sdr_sync::gardner::GardnerTiming;

    const SAMPLES_PER_SYMBOL: usize = 2;
    const FILTER_DELAY: usize = 6;
    // Three cascaded band-edge stages emphasize timing energy around half the
    // symbol rate. Only the timing detector sees the filtered waveform.
    let taps = [
        -1.0, 0.0, 6.0, 0.0, -15.0, 0.0, 20.0, 0.0, -15.0, 0.0, 6.0, 0.0, -1.0,
    ]
    .map(|tap| tap / 64.0);
    let input = waveform(SAMPLES_PER_SYMBOL, ppm, seed);
    let mut filtered = vec![Iq32::default(); input.len()];
    Fir::new(&taps)?.process(&input, &mut filtered)?;
    let mut timing = GardnerTiming::with_tracking(0.0, 0.075, 128, 0.006, 0.00001)?;
    let mut errors = Vec::with_capacity(SYMBOLS);
    for (index, sample) in filtered.into_iter().skip(FILTER_DELAY).enumerate() {
        let fraction = timing.fractional_phase();
        if timing.push(sample).is_some() {
            // The newest sample is two input intervals past the left endpoint.
            let position = index as f64 - 2.0 + fraction;
            let error = clock_time(position, SAMPLES_PER_SYMBOL, ppm) - errors.len() as f64;
            errors.push(error);
            if errors.len() == SYMBOLS {
                break;
            }
        }
    }
    certify(
        "Gardner",
        ppm,
        seed,
        &errors,
        FILTER_DELAY / SAMPLES_PER_SYMBOL,
    );
    Ok(())
}

#[test]
fn gardner_positive_clock_drift() -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(200, SEED)
}

#[test]
fn gardner_negative_clock_drift() -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(-200, SEED)
}

fn mueller_muller_pull_in(ppm: i32, seed: u64) -> Result<(), sdr_dsp::PhyError> {
    use sdr_dsp::{DspBlock, Iq32};
    use sdr_sync::{farrow::CubicFarrow, mueller::MuellerMullerTiming};

    const SAMPLES_PER_SYMBOL: usize = 2;
    let input = waveform(SAMPLES_PER_SYMBOL, ppm, seed);
    let mut timing = MuellerMullerTiming::new(0.01, 0.000005)?;
    let mut farrow = CubicFarrow::new(0.0)?;
    let mut cursor = 0;
    let mut errors = Vec::with_capacity(SYMBOLS);
    for symbol in 0..SYMBOLS {
        // The loop advances in symbol intervals. Farrow interpolates the original
        // two samples per symbol before the detector receives one observation.
        let position =
            1.0 + SAMPLES_PER_SYMBOL as f64 * (cursor as f64 + timing.fractional_phase());
        let left = position.floor() as usize;
        let fraction = (position - left as f64) as f32;
        // Replay exactly the four support samples, including when the loop
        // reuses or skips an interval. Only the interpolated output goes to M&M.
        farrow.reset();
        farrow.set_fraction(fraction)?;
        let mut output = [Iq32::default()];
        farrow.process(&input[left - 1..=left + 2], &mut output)?;
        let [sample] = output;
        let level = std::f32::consts::FRAC_1_SQRT_2;
        let decision = Iq32 {
            re: level.copysign(sample.re),
            im: level.copysign(sample.im),
        };
        let position = left as f64 + f64::from(fraction);
        cursor += timing.push(sample, decision);
        let error = clock_time(position, SAMPLES_PER_SYMBOL, ppm) - symbol as f64;
        errors.push(error);
    }
    certify("Mueller and Muller", ppm, seed, &errors, 0);
    Ok(())
}

#[test]
fn mueller_muller_positive_clock_drift() -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(200, SEED)
}

#[test]
fn mueller_muller_negative_clock_drift() -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(-200, SEED)
}

#[test]
fn gardner_positive_clock_drift_seed_f17b() -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(200, 0xf17b_cc18_cf92_d546)
}

#[test]
fn gardner_negative_clock_drift_seed_f17b() -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(-200, 0xf17b_cc18_cf92_d546)
}

#[test]
fn gardner_positive_clock_drift_seed_8fb3() -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(200, 0x8fb3_45d2_4edd_515b)
}

#[test]
fn gardner_negative_clock_drift_seed_8fb3() -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(-200, 0x8fb3_45d2_4edd_515b)
}

#[test]
fn mueller_muller_positive_clock_drift_seed_f17b() -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(200, 0xf17b_cc18_cf92_d546)
}

#[test]
fn mueller_muller_negative_clock_drift_seed_f17b() -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(-200, 0xf17b_cc18_cf92_d546)
}

#[test]
fn mueller_muller_positive_clock_drift_seed_8fb3() -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(200, 0x8fb3_45d2_4edd_515b)
}

#[test]
fn mueller_muller_negative_clock_drift_seed_8fb3() -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(-200, 0x8fb3_45d2_4edd_515b)
}
