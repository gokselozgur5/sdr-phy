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
    // Input index 1 is the uncorrected symbol-zero anchor for both loops.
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
    let errors =
        fitted_errors(&positions, 0, Lookahead::Growing(2)).expect("valid increasing positions");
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

#[derive(Clone, Copy)]
enum Lookahead {
    // Gardner uses the full lookahead starting with symbol 1.
    Fixed(usize),
    // Mueller-Muller starts at symbol 1 with no lookahead and grows to the limit.
    Growing(usize),
}

impl Lookahead {
    fn limit(self) -> usize {
        match self {
            Self::Fixed(limit) | Self::Growing(limit) => limit,
        }
    }
}

// Measure the constant-rate clock estimate using the selected observation schedule.
fn fitted_errors(
    raw_positions: &[f64],
    ppm: i32,
    lookahead: Lookahead,
) -> Result<Vec<f64>, sdr_dsp::PhyError> {
    use sdr_dsp::PhyError;
    use sdr_sync::acquisition::LinearSymbolClock;

    let required = SYMBOLS + lookahead.limit();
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
        let end = symbol
            + match lookahead {
                Lookahead::Fixed(limit) => limit,
                Lookahead::Growing(limit) => (symbol - 1).min(limit),
            };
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

// Secondary LinearSymbolClock diagnostic for the reconstructed clock.
fn check_linear_symbol_clock(
    name: &str,
    ppm: i32,
    seed: u64,
    raw_positions: &[f64],
    lookahead: Lookahead,
    detector_latency: usize,
) -> Result<(), sdr_dsp::PhyError> {
    let case = format!("{name}, {ppm:+} ppm, seed {seed:#018x}");
    let errors = fitted_errors(raw_positions, ppm, lookahead).inspect_err(|error| {
        eprintln!("{case}: timing trace failed: {error:?}");
    })?;
    assert_eq!(errors.len(), SYMBOLS, "{case}: incomplete timing trace");
    assert_eq!(raw_positions[1], 2.0, "{case}: first detector position");
    let observation_latency = lookahead.limit() + detector_latency;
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
        "{case}: convergence={convergence:?} observations, lookahead and detector latency={observation_latency} symbols, \
         steady RMS={steady:.6} T, worst rolling RMS after {DEADLINE}={worst_rolling:.6} T, \
         first failing window (end index, RMS)={first_bad_window:?}, \
         first half-symbol excursion (index, error)={first_slip:?}"
    );
    eprintln!("{report}");
    assert!(
        convergence.is_some_and(|count| count + observation_latency <= DEADLINE)
            && steady < MAX_RMS
            && first_slip.is_none(),
        "{report}"
    );
    Ok(())
}

fn gardner_positions(
    ppm: i32,
    seed: u64,
    mut timing: sdr_sync::acquisition::GardnerAcquisition,
    length: usize,
) -> Vec<f64> {
    let mut positions = vec![1.0];
    positions.extend(
        waveform(2, ppm, seed)
            .into_iter()
            .filter_map(|sample| timing.push(sample))
            .take(length - 1),
    );
    positions
}

fn gardner_pull_in(ppm: i32, seed: u64) -> Result<(), sdr_dsp::PhyError> {
    use sdr_sync::acquisition::GardnerAcquisition;

    const LOOKAHEAD: usize = 168;
    const DETECTOR_DELAY: usize = 3;
    let timing = GardnerAcquisition::new(0.032, 64, 0.028, 0.00003)?;
    let raw_positions = gardner_positions(ppm, seed, timing, SYMBOLS + LOOKAHEAD);
    check_linear_symbol_clock(
        "Gardner",
        ppm,
        seed,
        &raw_positions,
        Lookahead::Fixed(LOOKAHEAD),
        DETECTOR_DELAY,
    )
}

#[test]
fn secondary_linear_symbol_clock_gardner_positive_clock_drift() -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(200, SEED)
}

#[test]
fn secondary_linear_symbol_clock_gardner_negative_clock_drift() -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(-200, SEED)
}

fn mueller_muller_positions(
    ppm: i32,
    seed: u64,
    mut timing: sdr_sync::mueller::MuellerMullerTiming,
    length: usize,
) -> Result<Vec<f64>, sdr_dsp::PhyError> {
    use sdr_dsp::{DspBlock, Iq32, PhyError};
    use sdr_sync::farrow::CubicFarrow;

    const SAMPLES_PER_SYMBOL: usize = 2;
    let input = waveform(SAMPLES_PER_SYMBOL, ppm, seed);
    let mut farrow = CubicFarrow::new(0.0)?;
    let mut cursor = 0;
    let mut raw_positions = Vec::with_capacity(length);
    raw_positions.push(1.0);
    for _ in 1..length {
        // The loop advances in symbol intervals. Farrow interpolates the original
        // two samples per symbol before the detector receives one observation.
        let position =
            1.0 + SAMPLES_PER_SYMBOL as f64 * (cursor as f64 + timing.fractional_phase());
        let left = position.floor();
        if !position.is_finite() || left < 1.0 || left + 2.0 >= input.len() as f64 {
            return Err(PhyError::InvalidParameter("Farrow support position"));
        }
        let left = left as usize;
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
        raw_positions.push(left as f64 + f64::from(fraction));
        cursor += timing.push(sample, decision);
    }
    Ok(raw_positions)
}

fn mueller_muller_pull_in(ppm: i32, seed: u64) -> Result<(), sdr_dsp::PhyError> {
    use sdr_sync::mueller::MuellerMullerTiming;

    const LOOKAHEAD: usize = 144;
    const INTERPOLATION_DELAY: usize = 1;
    let timing = MuellerMullerTiming::centered_acquisition(0.012, 0.000016)?;
    let raw_positions = mueller_muller_positions(ppm, seed, timing, SYMBOLS + LOOKAHEAD)?;
    check_linear_symbol_clock(
        "Mueller and Muller",
        ppm,
        seed,
        &raw_positions,
        Lookahead::Growing(LOOKAHEAD),
        INTERPOLATION_DELAY,
    )
}

#[test]
fn secondary_linear_symbol_clock_mueller_muller_positive_clock_drift(
) -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(200, SEED)
}

#[test]
fn secondary_linear_symbol_clock_mueller_muller_negative_clock_drift(
) -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(-200, SEED)
}

#[test]
fn secondary_linear_symbol_clock_gardner_positive_clock_drift_seed_f17b(
) -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(200, 0xf17b_cc18_cf92_d546)
}

#[test]
fn secondary_linear_symbol_clock_gardner_negative_clock_drift_seed_f17b(
) -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(-200, 0xf17b_cc18_cf92_d546)
}

#[test]
fn secondary_linear_symbol_clock_gardner_positive_clock_drift_seed_8fb3(
) -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(200, 0x8fb3_45d2_4edd_515b)
}

#[test]
fn secondary_linear_symbol_clock_gardner_negative_clock_drift_seed_8fb3(
) -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(-200, 0x8fb3_45d2_4edd_515b)
}

#[test]
fn secondary_linear_symbol_clock_mueller_muller_positive_clock_drift_seed_f17b(
) -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(200, 0xf17b_cc18_cf92_d546)
}

#[test]
fn secondary_linear_symbol_clock_mueller_muller_negative_clock_drift_seed_f17b(
) -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(-200, 0xf17b_cc18_cf92_d546)
}

#[test]
fn secondary_linear_symbol_clock_mueller_muller_positive_clock_drift_seed_8fb3(
) -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(200, 0x8fb3_45d2_4edd_515b)
}

#[test]
fn secondary_linear_symbol_clock_mueller_muller_negative_clock_drift_seed_8fb3(
) -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(-200, 0x8fb3_45d2_4edd_515b)
}

#[test]
fn secondary_linear_symbol_clock_gardner_negative_clock_drift_seed_d851(
) -> Result<(), sdr_dsp::PhyError> {
    gardner_pull_in(-200, 0xd851_9253_ac1f_1160)
}

#[test]
fn secondary_linear_symbol_clock_mueller_muller_positive_clock_drift_seed_42fe(
) -> Result<(), sdr_dsp::PhyError> {
    mueller_muller_pull_in(200, 0x42fe_19b7_a100_962e)
}

#[derive(Debug)]
struct RawTimingMetrics {
    peak_absolute_error: f64,
    first_sample_violation: Option<(usize, f64)>,
    peak_long_window_rms: f64,
    first_long_window_violation: Option<(usize, f64)>,
    acquisition_symbols: Option<usize>,
    steady_rms: f64,
    first_excursion: Option<(usize, f64)>,
    peak_late_window_rms: f64,
    first_failing_late_window: Option<(usize, f64)>,
    late_window_count: usize,
    failing_late_window_count: usize,
}

fn raw_timing_metrics(errors: &[f64], detector_delay: usize) -> RawTimingMetrics {
    const MAX_ABSOLUTE_ERROR: f64 = 0.125;
    const LONG_WINDOW: usize = SYMBOLS / 4;

    let steady = errors.get(DEADLINE..).unwrap_or_default();
    let acquisition_start = errors
        .windows(LOCK_WINDOW)
        .position(|window| rms(window) < MAX_RMS);
    let mut metrics = RawTimingMetrics {
        peak_absolute_error: 0.0,
        first_sample_violation: None,
        peak_long_window_rms: 0.0,
        first_long_window_violation: None,
        acquisition_symbols: acquisition_start.map(|start| start + LOCK_WINDOW + detector_delay),
        steady_rms: rms(steady),
        first_excursion: errors
            .iter()
            .copied()
            .enumerate()
            .find(|(index, error)| !error.is_finite() || (*index != 0 && error.abs() >= 0.5)),
        peak_late_window_rms: 0.0,
        first_failing_late_window: None,
        late_window_count: 0,
        failing_late_window_count: 0,
    };
    if let Some(start) = acquisition_start {
        let acquired = &errors[start..];
        for (index, &error) in (start..).zip(acquired) {
            let magnitude = finite_or_infinity(error.abs());
            metrics.peak_absolute_error = metrics.peak_absolute_error.max(magnitude);
            if magnitude >= MAX_ABSOLUTE_ERROR {
                metrics.first_sample_violation.get_or_insert((index, error));
            }
        }
        for (end, window) in (start + LONG_WINDOW - 1..).zip(acquired.windows(LONG_WINDOW)) {
            let value = finite_or_infinity(rms(window));
            metrics.peak_long_window_rms = metrics.peak_long_window_rms.max(value);
            if value >= MAX_RMS {
                metrics
                    .first_long_window_violation
                    .get_or_insert((end, value));
            }
        }
    }
    for (start, window) in steady.windows(LOCK_WINDOW).enumerate() {
        let value = rms(window);
        let value = if value.is_finite() {
            value
        } else {
            f64::INFINITY
        };
        metrics.peak_late_window_rms = metrics.peak_late_window_rms.max(value);
        metrics.late_window_count += 1;
        if value >= MAX_RMS {
            metrics.failing_late_window_count += 1;
            let end = DEADLINE + start + LOCK_WINDOW - 1;
            metrics
                .first_failing_late_window
                .get_or_insert((end, value));
        }
    }
    metrics
}

fn finite_or_infinity(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        f64::INFINITY
    }
}

impl RawTimingMetrics {
    fn meets_requirements(&self) -> bool {
        self.acquisition_symbols
            .is_some_and(|count| count <= DEADLINE)
            && self.steady_rms < MAX_RMS
            && self.first_excursion.is_none()
            && self.first_sample_violation.is_none()
            && self.first_long_window_violation.is_none()
    }
}

// Primary REQ-018 measurement follows the timing row in docs/VERIFICATION.md
// and the unwrapped clock check in #190. Both loops use the same two-sample
// matched QPSK waveform with 12 dB Es/N0 at the symbol center. Gardner returns
// centers using the phase before the emitting push, with filter and Farrow
// support delays removed. Mueller-Muller records the position passed to
// Farrow at its actual fraction precision and feeds back one sliced observation
// per symbol. The independent clock is used only to score the positions.
//
// Symbol zero is the 0.45 T anchor. At each completed 64-symbol window,
// compute RMS over the raw unwrapped errors through that observation. Charge
// the detector delay to the first window below 0.04 T and require the adjusted
// observation count to be at most 300. Reject nonfinite errors throughout
// the trace and half-symbol excursions after the anchor. The steady RMS
// uses symbols 300 through 4095 inclusive.
//
// From the start of the first acquiring window through the final sample,
// require every absolute error to be below 0.125 T, one quarter of a sample
// interval at two samples per symbol. Report the peak and first violation.
//
// Over that same span, require RMS below 0.04 T in every complete overlapping
// 1024-symbol window, one quarter of the full trace. Report the peak RMS and
// the end index of the first failing window.
//
// Complete overlapping 64-symbol windows within the steady interval quantify
// short noise excursions separately. Report their peak RMS, exceedance count,
// and first exceedance end index.
fn check_raw_timing(
    name: &str,
    ppm: i32,
    seed: u64,
    positions: Result<Vec<f64>, sdr_dsp::PhyError>,
    detector_delay: usize,
) {
    let case = format!("{name}, {ppm:+} ppm, seed {seed:#018x}");
    let positions =
        positions.unwrap_or_else(|error| panic!("{case}: timing trace failed: {error:?}"));
    assert_eq!(positions.len(), SYMBOLS, "{case}: incomplete timing trace");
    let errors: Vec<_> = positions
        .into_iter()
        .enumerate()
        .map(|(symbol, position)| clock_time(position, 2, ppm) - symbol as f64)
        .collect();
    assert_eq!(errors[0], 0.45, "{case}: initial timing offset");
    let metrics = raw_timing_metrics(&errors, detector_delay);
    eprintln!("{case}: detector delay={detector_delay} symbols, {metrics:?}");
    assert!(metrics.meets_requirements(), "{case}: {metrics:?}");
}

fn raw_timing_cases() -> impl Iterator<Item = (i32, u64)> {
    const INCREMENT: u64 = 0x9e37_79b9_7f4a_7c15;
    const ADDITIONAL_SEEDS: [u64; 10] = [
        0xd851_9253_ac1f_1160,
        0x42fe_19b7_a100_962e,
        0x6ff4_550f_ba81_78d6,
        0x95f6_1294_f863_f988,
        0x8b2f_791b_338e_4aa6,
        0xf7de_260a_0a95_336a,
        0x724d_6be6_a357_0f5b,
        0x8fe6_dfa7_0826_109a,
        0xe869_4aab_c087_aa1e,
        0x9d22_ec99_d80a_7feb,
    ];
    (0..33)
        .map(|index| SEED.wrapping_add(INCREMENT.wrapping_mul(index)))
        .chain(ADDITIONAL_SEEDS)
        .flat_map(|seed| [(-200, seed), (200, seed)])
}

#[test]
fn primary_req018_gardner_raw_sample_times() {
    use sdr_sync::acquisition::GardnerAcquisition;

    for (ppm, seed) in raw_timing_cases() {
        let positions = GardnerAcquisition::new(0.018, 144, 0.012, 0.000013)
            .map(|timing| gardner_positions(ppm, seed, timing, SYMBOLS));
        check_raw_timing("Gardner", ppm, seed, positions, 3);
    }
}

#[test]
fn primary_req018_mueller_muller_raw_sample_times() {
    use sdr_sync::mueller::MuellerMullerTiming;

    for (ppm, seed) in raw_timing_cases() {
        let positions = MuellerMullerTiming::centered_acquisition(0.008, 0.000016)
            .and_then(|timing| mueller_muller_positions(ppm, seed, timing, SYMBOLS));
        check_raw_timing("Mueller-Muller", ppm, seed, positions, 1);
    }
}

#[test]
fn raw_timing_records_transient_crossing_before_sustained_error() {
    let mut errors = [0.0; SYMBOLS];
    errors[0] = 0.45;
    errors[LOCK_WINDOW + 1..].fill(0.08);
    let metrics = raw_timing_metrics(&errors, 3);
    assert_eq!(metrics.acquisition_symbols, Some(LOCK_WINDOW + 1 + 3));
    assert!(metrics.steady_rms >= MAX_RMS);
    assert!(!metrics.meets_requirements());
}

#[test]
fn raw_timing_sustained_bad_input_never_acquires() {
    let mut errors = [0.05; SYMBOLS];
    errors[0] = 0.45;
    let metrics = raw_timing_metrics(&errors, 1);
    assert_eq!(metrics.acquisition_symbols, None);
    assert_eq!(metrics.failing_late_window_count, metrics.late_window_count);
    assert!(!metrics.meets_requirements());
}

#[test]
fn raw_timing_charges_detector_delay_at_deadline() {
    let mut errors = [0.0; SYMBOLS];
    errors[..DEADLINE - LOCK_WINDOW - 3].fill(0.45);
    let on_time = raw_timing_metrics(&errors, 3);
    assert_eq!(on_time.acquisition_symbols, Some(DEADLINE));
    assert!(on_time.meets_requirements());
    assert!(!raw_timing_metrics(&errors, 4).meets_requirements());
}

#[test]
fn raw_timing_reports_isolated_late_outlier_separately_from_steady_rms() {
    let mut errors = [0.0; SYMBOLS];
    errors[0] = 0.45;
    let first_late_end = DEADLINE + LOCK_WINDOW - 1;
    errors[first_late_end] = 0.4;
    let metrics = raw_timing_metrics(&errors, 1);
    assert!(!metrics.meets_requirements());
    assert!(metrics.peak_late_window_rms > MAX_RMS);
    assert_eq!(
        metrics.first_failing_late_window,
        Some((first_late_end, metrics.peak_late_window_rms)),
    );
    assert_eq!(metrics.late_window_count, SYMBOLS - first_late_end);
    assert_eq!(metrics.failing_late_window_count, LOCK_WINDOW);
}

#[test]
fn raw_timing_rejects_slips_and_nonfinite_errors_during_acquisition() {
    for error in [-0.5, 0.5, 1.0, f64::NAN, f64::INFINITY] {
        let mut errors = [0.0; SYMBOLS];
        errors[0] = 0.45;
        errors[1] = error;
        let metrics = raw_timing_metrics(&errors, 3);
        let (index, reported) = metrics.first_excursion.expect("invalid error at symbol 1");
        assert_eq!(index, 1);
        assert_eq!(reported.to_bits(), error.to_bits());
        assert_eq!(metrics.steady_rms, 0.0);
        assert!(!metrics.meets_requirements());
    }
}

#[test]
fn raw_timing_rejects_isolated_eighth_symbol_excursion() {
    let mut errors = [0.0; SYMBOLS];
    errors[0] = 0.45;
    errors[DEADLINE] = -0.126;
    let metrics = raw_timing_metrics(&errors, 1);
    assert!(metrics.steady_rms < MAX_RMS);
    assert!(metrics.first_excursion.is_none());
    assert!(!metrics.meets_requirements());
}

#[test]
fn raw_timing_rejects_localized_bias_after_transient_lock() {
    let mut errors = [0.0; SYMBOLS];
    errors[0] = 0.45;
    errors[LOCK_WINDOW + 474..][..1100].fill(0.06);
    assert!(rms(&errors) < MAX_RMS);

    let metrics = raw_timing_metrics(&errors, 1);
    assert_eq!(metrics.acquisition_symbols, Some(LOCK_WINDOW + 2));
    assert!(metrics.steady_rms < MAX_RMS);
    assert!(metrics.first_excursion.is_none());
    assert!(metrics.first_sample_violation.is_none());
    assert!(metrics.peak_long_window_rms >= MAX_RMS);
    assert!(metrics.first_long_window_violation.is_some());
    assert!(!metrics.meets_requirements());
}

#[test]
fn raw_timing_rejects_bias_between_disjoint_window_starts() {
    let mut errors = [0.0; SYMBOLS];
    errors[..LOCK_WINDOW].fill(0.45);
    errors[LOCK_WINDOW + 474..][..1100].fill(0.05);
    let acquired = &errors[LOCK_WINDOW..];
    assert!(acquired
        .as_chunks::<1024>()
        .0
        .iter()
        .all(|window| rms(window) < MAX_RMS));
    assert!(rms(acquired) < MAX_RMS);
    assert!(!raw_timing_metrics(&errors, 1).meets_requirements());
}

#[test]
fn raw_timing_rejects_late_drift_with_low_whole_trace_rms() {
    let mut errors = [0.0; SYMBOLS];
    errors[0] = 0.45;
    for (index, error) in errors[SYMBOLS - 1024..].iter_mut().enumerate() {
        *error = 0.035 + 0.02 * index as f64 / 1023.0;
    }
    assert!(rms(&errors) < MAX_RMS);
    assert!(!raw_timing_metrics(&errors, 1).meets_requirements());
}

#[test]
fn raw_timing_sample_limit_is_strict_at_both_ends() {
    for index in [1, SYMBOLS - 1] {
        let mut errors = [0.0; SYMBOLS];
        errors[0] = 0.45;
        errors[index] = -0.125;
        let metrics = raw_timing_metrics(&errors, 1);
        assert_eq!(metrics.acquisition_symbols, Some(LOCK_WINDOW + 2));
        assert_eq!(metrics.first_sample_violation, Some((index, -0.125)));
        assert_eq!(metrics.peak_absolute_error, 0.125);
        assert!(!metrics.meets_requirements());
    }
}

#[test]
fn raw_timing_long_window_limit_is_strict_at_both_ends() {
    for (index, first_end) in [(65, 1024), (SYMBOLS - 1, SYMBOLS - 1)] {
        let mut errors = [0.0; SYMBOLS];
        errors[0] = 0.45;
        // One error in a 1024-symbol range contributes its magnitude divided by 32.
        errors[index] = 32.0 * MAX_RMS;
        let metrics = raw_timing_metrics(&errors, 1);
        assert_eq!(metrics.acquisition_symbols, Some(LOCK_WINDOW + 2));
        assert_eq!(
            metrics.first_long_window_violation,
            Some((first_end, MAX_RMS))
        );
        assert_eq!(metrics.peak_long_window_rms, MAX_RMS);
    }
}

#[test]
fn raw_timing_handles_nonfinite_data_and_missing_lock() {
    let mut errors = [0.0; SYMBOLS];
    errors[0] = f64::NAN;
    let invalid_anchor = raw_timing_metrics(&errors, 1);
    assert_eq!(
        invalid_anchor.first_excursion.map(|(index, _)| index),
        Some(0)
    );
    assert!(!invalid_anchor.meets_requirements());

    errors[0] = 0.45;
    errors[SYMBOLS - 1] = f64::NAN;
    let invalid_tail = raw_timing_metrics(&errors, 1);
    assert_eq!(invalid_tail.peak_absolute_error, f64::INFINITY);
    assert_eq!(invalid_tail.peak_long_window_rms, f64::INFINITY);
    assert!(!invalid_tail.meets_requirements());

    let incomplete = raw_timing_metrics(&errors[..LOCK_WINDOW - 1], 1);
    assert_eq!(incomplete.acquisition_symbols, None);
    assert!(!incomplete.meets_requirements());
}
