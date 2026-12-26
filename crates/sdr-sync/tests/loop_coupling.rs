//! Joint timing and carrier acquisition through a mid-stream amplitude step.

#![forbid(unsafe_code)]

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

use sdr_dsp::Iq32;

const SEED: u64 = 0x5344_525F_5048_5931;
const SYMBOLS: usize = 4096;
const PULSE_SPAN: usize = 12;

// SplitMix64 and Box-Muller, as in the timing fixture.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        bits ^ (bits >> 31)
    }

    fn uniform(&mut self) -> f64 {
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
    let edge = 2.0 * ROLLOFF * t;
    if t == 0.0 {
        1.0
    } else if (edge.abs() - 1.0).abs() < 1e-12 {
        ROLLOFF * (PI / (2.0 * ROLLOFF)).sin() / 2.0
    } else {
        (PI * t).sin() / (PI * t) * (PI * ROLLOFF * t).cos() / (1.0 - edge.powi(2))
    }
}

// Symbol time of an input sample. The receiver samples at two per symbol.
fn clock_time(sample: f64, ppm: f64) -> f64 {
    0.45 + (sample - 1.0) / (2.0 * (1.0 + ppm * 1e-6))
}

#[derive(Clone, Copy)]
struct Impairment {
    ppm: f64,
    cycles_per_symbol: f64,
}

fn labels() -> Vec<(f64, f64)> {
    let mut data = Random(SEED);
    let mut sign = || FRAC_1_SQRT_2.copysign(if data.next() >> 63 == 0 { -1.0 } else { 1.0 });
    (0..SYMBOLS + 2 * PULSE_SPAN)
        .map(|_| (sign(), sign()))
        .collect()
}

// Matched QPSK at 15 dB Es/N0 with both clock and carrier offsets. The level
// steps from 1.0 to `late_level` halfway through, noise included.
fn waveform(symbols: &[(f64, f64)], offset: Impairment, late_level: f64) -> Vec<Iq32> {
    let mut noise = Random(!SEED);
    let sigma = (0.5 * 10_f64.powf(-1.5)).sqrt();
    let samples = 2 * (SYMBOLS - PULSE_SPAN);
    (0..samples)
        .map(|index| {
            let t = clock_time(index as f64, offset.ppm);
            let center = t.round() as isize;
            let (mut re, mut im) = (0.0, 0.0);
            for k in center - PULSE_SPAN as isize..=center + PULSE_SPAN as isize {
                if let Some(&(i, q)) = usize::try_from(k).ok().and_then(|k| symbols.get(k)) {
                    let weight = raised_cosine(t - k as f64);
                    re += i * weight;
                    im += q * weight;
                }
            }
            let (sin, cos) = (TAU * offset.cycles_per_symbol * t).sin_cos();
            let (i, q) = noise.gaussian_pair();
            let level = if index < samples / 2 { 1.0 } else { late_level };
            Iq32 {
                re: (level * (re * cos - im * sin + sigma * i)) as f32,
                im: (level * (re * sin + im * cos + sigma * q)) as f32,
            }
        })
        .collect()
}

struct Recovered {
    time: f64,
    symbol: Iq32,
    // True carrier phase minus the loop correction, modulo the QPSK ambiguity.
    phase_residual: f64,
}

// Gains: RmsGain from gain.rs, timing from timing.rs, carrier from lock.rs.
fn receive(input: &[Iq32], offset: Impairment) -> Result<Vec<Recovered>, sdr_dsp::PhyError> {
    use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};
    use sdr_sync::gain::RmsGain;
    use sdr_sync::gardner::GardnerTiming;

    let mut gain = RmsGain::new(1.0, [0.1, 10.0], 0.125)?;
    let mut timing = GardnerTiming::with_tracking(0.0, 0.018, 144, 0.012, 0.000013)?;
    let mut carrier = CostasLoop::new(Psk::Qpsk, CostasGains::new(0.05, 0.0005, 0.1)?);
    let mut output = Vec::new();
    for (index, &sample) in input.iter().enumerate() {
        // An emitted center lies between the two samples preceding the newest.
        let fraction = timing.fractional_phase();
        let Some(center) = timing.push(gain.apply(sample)) else {
            continue;
        };
        let time = clock_time(index as f64 - 2.0 + fraction, offset.ppm);
        let symbol = carrier.track(center);
        let (a, b) = (f64::from(center.re), f64::from(center.im));
        let (c, d) = (f64::from(symbol.re), f64::from(symbol.im));
        let correction = (b * c - a * d).atan2(a * c + b * d);
        let error = TAU * offset.cycles_per_symbol * time - correction;
        output.push(Recovered {
            time,
            symbol,
            phase_residual: (4.0 * error).sin().atan2((4.0 * error).cos()) / 4.0,
        });
    }
    Ok(output)
}

const SUSTAINED: usize = 32;

// Index of the last symbol in the first run of 32 that satisfies `within`.
fn acquisition(trace: &[Recovered], within: impl Fn(&Recovered) -> bool) -> Option<usize> {
    let mut run = 0;
    trace.iter().position(|symbol| {
        run = if within(symbol) { run + 1 } else { 0 };
        run == SUSTAINED
    })
}

// Errors after `start` under the single quarter-turn that fits the labels best.
// A timing slip breaks the consecutive label indices and fails here.
fn errors_after(trace: &[Recovered], labels: &[(f64, f64)], start: usize) -> usize {
    let tail = &trace[start + 1..];
    for pair in tail.windows(2) {
        let step = pair[1].time.round() - pair[0].time.round();
        assert_eq!(step, 1.0, "timing slip at symbol time {}", pair[1].time);
    }
    (0..4)
        .map(|turn| {
            let (sin, cos) = (f64::from(turn) * FRAC_PI_2).sin_cos();
            tail.iter()
                .filter(|recovered| {
                    let (i, q) = labels[recovered.time.round() as usize];
                    let re = f64::from(recovered.symbol.re);
                    let im = f64::from(recovered.symbol.im);
                    !((re * cos - im * sin) * i > 0.0 && (re * sin + im * cos) * q > 0.0)
                })
                .count()
        })
        .min()
        .unwrap_or(tail.len())
}

// Both loops must be acquired well before the step, so the step is a disturbance
// to a locked receiver rather than part of the initial pull-in.
const DEADLINE: usize = 1000;

fn check(offset: Impairment, late_level: f64) -> Result<(), sdr_dsp::PhyError> {
    let labels = labels();
    let trace = receive(&waveform(&labels, offset, late_level), offset)?;
    let case = format!(
        "seed {SEED:#018x}, {:+} ppm, {:+} cycles/symbol, late level {late_level}",
        offset.ppm, offset.cycles_per_symbol
    );
    let timing = acquisition(&trace, |symbol| {
        (symbol.time - symbol.time.round()).abs() < 0.125
    });
    let carrier = acquisition(&trace, |symbol| {
        symbol.phase_residual.abs() < 10_f64.to_radians()
    });
    let (Some(timing), Some(carrier)) = (timing, carrier) else {
        panic!("{case}: timing {timing:?}, carrier {carrier:?}");
    };
    eprintln!("{case}: timing acquisition {timing}, carrier acquisition {carrier}");
    assert!(timing < DEADLINE, "{case}: late timing acquisition");
    assert!(carrier < DEADLINE, "{case}: late carrier acquisition");
    assert!(
        trace.len() > SYMBOLS - 2 * PULSE_SPAN,
        "{case}: short trace"
    );
    let errors = errors_after(&trace, &labels, timing.max(carrier));
    assert_eq!(errors, 0, "{case}: symbol errors after acquisition");
    Ok(())
}

const OFFSETS: [Impairment; 2] = [
    Impairment {
        ppm: 200.0,
        cycles_per_symbol: 0.005,
    },
    Impairment {
        ppm: -200.0,
        cycles_per_symbol: -0.005,
    },
];

#[test]
fn recovers_labels_with_a_steady_level() -> Result<(), sdr_dsp::PhyError> {
    OFFSETS
        .into_iter()
        .try_for_each(|offset| check(offset, 1.0))
}

#[test]
fn recovers_labels_through_a_gain_step() -> Result<(), sdr_dsp::PhyError> {
    OFFSETS
        .into_iter()
        .try_for_each(|offset| check(offset, 0.25))
}

#[test]
fn recovers_labels_through_an_upward_gain_step() -> Result<(), sdr_dsp::PhyError> {
    OFFSETS
        .into_iter()
        .try_for_each(|offset| check(offset, 4.0))
}

#[test]
fn nonfinite_symbols_count_as_errors() {
    let labels = labels();
    let symbol = Iq32 {
        re: f32::NAN,
        im: f32::NAN,
    };
    let trace: Vec<_> = (0..64)
        .map(|index| Recovered {
            time: f64::from(index),
            symbol,
            phase_residual: 0.0,
        })
        .collect();
    assert_eq!(errors_after(&trace, &labels, 0), 63);
}
