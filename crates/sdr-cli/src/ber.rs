//! Seeded uncoded BER sweeps for offline command-line reports.

use sdr_channel::noise::AwgnChannel;
use sdr_channel::noise_energy::NoiseEnergy;
use sdr_channel::random::RandomSource;
use sdr_dsp::{DspBlock, Iq32, PhyError};
use sdr_mod::{Psk, Qam16};

const CHUNK_SYMBOLS: usize = 32;

fn noise_seed(seed: u64) -> u64 {
    // SplitMix64 finalizer, a bijection: distinct seeds keep distinct noise seeds.
    let mut z = seed ^ 0x6E6F_6973_6500_0001;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn complex_noise_power(modulation: Modulation, ebn0_db: f64) -> Result<f32, BerError> {
    let bits = modulation.bits_per_symbol();
    NoiseEnergy::new(bits, 1.0, 1)
        .and_then(|map| map.sample_noise_power(1.0 / bits as f64, ebn0_db))
        .map_err(|error| match error {
            PhyError::InvalidParameter(name) => BerError::InvalidParameter(name),
            other => BerError::Phy(other),
        })
}

/// Returns the complex AWGN power for one Eb/N0 point.
pub fn point_noise_power(modulation: Modulation, ebn0_db: f64) -> Result<f32, BerError> {
    complex_noise_power(modulation, ebn0_db)
}

fn fill_bits(rng: &mut RandomSource, bits: &mut [u8]) {
    let mut index = 0;
    while index < bits.len() {
        let word = rng.next_u64();
        for shift in 0..64 {
            if index == bits.len() {
                break;
            }
            bits[index] = ((word >> (63 - shift)) & 1) as u8;
            index += 1;
        }
    }
}

/// Fills `bits` from the seeded payload stream.
pub fn fill_seeded_bits(seed: u64, bits: &mut [u8]) {
    fill_bits(&mut RandomSource::new(seed), bits);
}

fn prepare_point(
    seed: u64,
    modulation: Modulation,
    ebn0_db: f64,
) -> Result<(RandomSource, AwgnChannel, f32), BerError> {
    let power = complex_noise_power(modulation, ebn0_db)?;
    let bits = RandomSource::new(seed);
    let channel = AwgnChannel::new(noise_seed(seed), power)?;
    let variance = (0.5 * f64::from(power)).max(f64::from(f32::MIN_POSITIVE)) as f32;
    Ok((bits, channel, variance))
}

/// Builds the payload RNG, noise channel and demapper variance for one point.
pub fn open_point(
    seed: u64,
    modulation: Modulation,
    ebn0_db: f64,
) -> Result<(RandomSource, AwgnChannel, f32), BerError> {
    prepare_point(seed, modulation, ebn0_db)
}

/// Errors from validating or running a BER sweep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BerError {
    /// A constructor or CLI argument is outside the supported range.
    InvalidParameter(&'static str),
    /// The sweep produced no operating points.
    EmptySweep,
    /// Start, stop, step or stop limits cannot form a measurement.
    ImpossibleRange,
    /// Received decisions were shorter than the transmitted bits.
    MissingSamples { expected: usize, provided: usize },
    /// The caller output cannot hold the next complete record.
    BufferTooSmall { required: usize, provided: usize },
    /// A modem or channel block rejected the request.
    Phy(PhyError),
}

impl From<PhyError> for BerError {
    fn from(error: PhyError) -> Self {
        Self::Phy(error)
    }
}

/// Uncoded constellations supported by the BER runner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modulation {
    /// One bit per symbol.
    Bpsk,
    /// Two bits per symbol.
    Qpsk,
    /// Four bits per Gray-coded symbol.
    Qam16,
}

impl Modulation {
    /// Canonical lowercase name written in BER reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bpsk => "bpsk",
            Self::Qpsk => "qpsk",
            Self::Qam16 => "qam16",
        }
    }

    /// Parses a canonical modulation name.
    pub fn parse(name: &str) -> Result<Self, BerError> {
        match name {
            "bpsk" => Ok(Self::Bpsk),
            "qpsk" => Ok(Self::Qpsk),
            "qam16" => Ok(Self::Qam16),
            _ => Err(BerError::InvalidParameter("modulation")),
        }
    }

    /// Returns the number of bits represented by each symbol.
    pub fn bits_per_symbol(self) -> usize {
        match self {
            Self::Bpsk => 1,
            Self::Qpsk => 2,
            Self::Qam16 => 4,
        }
    }
}

/// Inclusive Eb/N0 sweep with a shared seed and stop limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SweepSpec {
    /// Seed for payload bits. The noise generator seed is a mix of this value.
    pub seed: u64,
    /// Constellation measured at every point.
    pub modulation: Modulation,
    /// First Eb/N0 point in decibels.
    pub start_db: f64,
    /// Last Eb/N0 point in decibels.
    pub stop_db: f64,
    /// Positive step between points in decibels.
    pub step_db: f64,
    /// Maximum bits counted at each point.
    pub max_bits: u64,
    /// Stop a point after this many errors.
    pub max_errors: u64,
}

/// One completed sweep point in canonical report order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointReport {
    /// Seed used for this point.
    pub seed: u64,
    /// Modulation used for this point.
    pub modulation: Modulation,
    /// Observed bit errors.
    pub errors: u64,
    /// Bits counted at this point.
    pub bits: u64,
}

/// Rejects empty sweeps and ranges that cannot produce a measurement.
pub fn validate_sweep(spec: SweepSpec) -> Result<(), BerError> {
    let finite = spec.start_db.is_finite() && spec.stop_db.is_finite() && spec.step_db.is_finite();
    if !finite {
        return Err(BerError::InvalidParameter("ebn0"));
    }
    if spec.step_db <= 0.0 || spec.start_db > spec.stop_db {
        return Err(BerError::ImpossibleRange);
    }
    check_limits(spec.modulation, spec.max_bits, spec.max_errors)
}

fn check_limits(modulation: Modulation, max_bits: u64, max_errors: u64) -> Result<(), BerError> {
    if max_bits == 0 || max_errors == 0 {
        return Err(BerError::ImpossibleRange);
    }
    if !max_bits.is_multiple_of(modulation.bits_per_symbol() as u64) {
        return Err(BerError::InvalidParameter("max_bits"));
    }
    Ok(())
}

/// Expands an inclusive Eb/N0 grid. A valid range always holds its start.
pub fn expand_sweep(spec: SweepSpec) -> Result<Vec<f64>, BerError> {
    validate_sweep(spec)?;
    let mut points = Vec::new();
    let mut db = spec.start_db;
    while db <= spec.stop_db + 1e-12 {
        points.push(db);
        db += spec.step_db;
        if points.len() > 10_000 {
            return Err(BerError::ImpossibleRange);
        }
    }
    Ok(points)
}

/// Counts bit errors. A short decision slice is missing data, not zero errors.
pub fn count_errors(transmitted: &[u8], decided: &[u8]) -> Result<u64, BerError> {
    if decided.len() < transmitted.len() {
        return Err(BerError::MissingSamples {
            expected: transmitted.len(),
            provided: decided.len(),
        });
    }
    if decided.len() != transmitted.len() {
        return Err(BerError::InvalidParameter("decision length"));
    }
    if transmitted.iter().chain(decided).any(|&bit| bit > 1) {
        return Err(BerError::InvalidParameter("bits"));
    }
    Ok(transmitted
        .iter()
        .zip(decided)
        .filter(|(tx, rx)| tx != rx)
        .count() as u64)
}

fn map_chunk(modulation: Modulation, bits: &[u8], symbols: &mut [Iq32]) -> Result<usize, BerError> {
    Ok(match modulation {
        Modulation::Bpsk => Psk::Bpsk.map_bits(bits, symbols)?,
        Modulation::Qpsk => Psk::Qpsk.map_bits(bits, symbols)?,
        Modulation::Qam16 => Qam16.map_bits(bits, symbols)?,
    })
}

/// Maps one payload chunk onto constellation symbols.
pub fn map_payload(
    modulation: Modulation,
    bits: &[u8],
    symbols: &mut [Iq32],
) -> Result<usize, BerError> {
    map_chunk(modulation, bits, symbols)
}

fn demap_chunk(
    modulation: Modulation,
    symbols: &[Iq32],
    noise_var: f32,
    llrs: &mut [f32],
) -> Result<usize, BerError> {
    Ok(match modulation {
        Modulation::Bpsk => Psk::Bpsk.demap_maxlog(symbols, noise_var, llrs)?,
        Modulation::Qpsk => Psk::Qpsk.demap_maxlog(symbols, noise_var, llrs)?,
        Modulation::Qam16 => Qam16.demap_maxlog(symbols, noise_var, llrs)?,
    })
}

fn decide(llrs: &[f32], bits: &mut [u8]) -> Result<(), BerError> {
    if bits.len() < llrs.len() {
        return Err(BerError::MissingSamples {
            expected: llrs.len(),
            provided: bits.len(),
        });
    }
    for (llr, bit) in llrs.iter().zip(bits.iter_mut()) {
        *bit = u8::from(*llr < 0.0);
    }
    Ok(())
}

/// Demaps one symbol chunk and writes hard decisions from max-log LLRs.
pub fn decide_payload(
    modulation: Modulation,
    symbols: &[Iq32],
    noise_var: f32,
    bits: &mut [u8],
) -> Result<usize, BerError> {
    let mut llrs = [0.0_f32; CHUNK_SYMBOLS * 4];
    let count = demap_chunk(modulation, symbols, noise_var, &mut llrs)?;
    decide(&llrs[..count], bits)?;
    Ok(count)
}

fn measure_chunk(
    modulation: Modulation,
    bits_rng: &mut RandomSource,
    channel: &mut AwgnChannel,
    noise_var: f32,
    chunk_bits: usize,
) -> Result<u64, BerError> {
    let width = modulation.bits_per_symbol();
    if chunk_bits > CHUNK_SYMBOLS * width || !chunk_bits.is_multiple_of(width) {
        return Err(BerError::InvalidParameter("chunk_bits"));
    }
    let mut tx = [0_u8; CHUNK_SYMBOLS * 4];
    let mut decided = [0_u8; CHUNK_SYMBOLS * 4];
    let mut symbols = [Iq32::default(); CHUNK_SYMBOLS];
    let mut noisy = [Iq32::default(); CHUNK_SYMBOLS];
    fill_bits(bits_rng, &mut tx[..chunk_bits]);
    let nsym = map_chunk(modulation, &tx[..chunk_bits], &mut symbols)?;
    let produced = channel.process(&symbols[..nsym], &mut noisy)?;
    if produced != nsym {
        return Err(BerError::MissingSamples {
            expected: nsym,
            provided: produced,
        });
    }
    let decided_bits = decide_payload(modulation, &noisy[..produced], noise_var, &mut decided)?;
    if decided_bits != chunk_bits {
        return Err(BerError::MissingSamples {
            expected: chunk_bits,
            provided: decided_bits,
        });
    }
    count_errors(&tx[..chunk_bits], &decided[..chunk_bits])
}

/// Measures one seeded AWGN chunk and returns the error count.
///
/// `chunk_bits` must be a multiple of the bits per symbol and at most 32 symbols
/// wide. Any other value returns `BerError::InvalidParameter("chunk_bits")`
/// without drawing from the payload or noise stream.
pub fn measure_awgn_chunk(
    modulation: Modulation,
    bits_rng: &mut RandomSource,
    channel: &mut AwgnChannel,
    noise_var: f32,
    chunk_bits: usize,
) -> Result<u64, BerError> {
    measure_chunk(modulation, bits_rng, channel, noise_var, chunk_bits)
}

/// Returns the smaller of `remaining` and `cap`; a count too large for `T` yields `cap`.
fn chunk_len<T: TryFrom<u64> + Ord + Copy>(remaining: u64, cap: T) -> T {
    T::try_from(remaining).map_or(cap, |left| left.min(cap))
}

/// Measures one seeded AWGN point and stops at the bit or error limit.
pub fn measure_point(
    seed: u64,
    modulation: Modulation,
    ebn0_db: f64,
    max_bits: u64,
    max_errors: u64,
) -> Result<PointReport, BerError> {
    check_limits(modulation, max_bits, max_errors)?;
    let width = modulation.bits_per_symbol();
    let (mut bits_rng, mut channel, noise_var) = prepare_point(seed, modulation, ebn0_db)?;
    let (mut errors, mut bits) = (0_u64, 0_u64);
    while bits < max_bits && errors < max_errors {
        let chunk_bits = chunk_len(max_bits - bits, CHUNK_SYMBOLS * width);
        errors += measure_chunk(
            modulation,
            &mut bits_rng,
            &mut channel,
            noise_var,
            chunk_bits,
        )?;
        bits += chunk_bits as u64;
    }
    Ok(PointReport {
        seed,
        modulation,
        errors,
        bits,
    })
}

/// Runs every validated sweep point with the same seed and modulation.
pub fn run_sweep(spec: SweepSpec) -> Result<Vec<PointReport>, BerError> {
    let points = expand_sweep(spec)?;
    let mut reports = Vec::with_capacity(points.len());
    for ebn0_db in points {
        reports.push(measure_point(
            spec.seed,
            spec.modulation,
            ebn0_db,
            spec.max_bits,
            spec.max_errors,
        )?);
    }
    Ok(reports)
}

/// Formats one point as `seed modulation errors bits` plus a newline.
pub fn format_report(report: PointReport) -> String {
    format!(
        "{} {} {} {}\n",
        report.seed,
        report.modulation.as_str(),
        report.errors,
        report.bits
    )
}

/// Serializes every point in sweep order. An empty report is rejected.
pub fn report_bytes(reports: &[PointReport]) -> Result<Vec<u8>, BerError> {
    if reports.is_empty() {
        return Err(BerError::EmptySweep);
    }
    let mut out = Vec::new();
    for report in reports {
        out.extend_from_slice(format_report(*report).as_bytes());
    }
    Ok(out)
}

/// Writes canonical report bytes. A short output leaves `output` unchanged.
pub fn write_reports(reports: &[PointReport], output: &mut [u8]) -> Result<usize, BerError> {
    let bytes = report_bytes(reports)?;
    if output.len() < bytes.len() {
        return Err(BerError::BufferTooSmall {
            required: bytes.len(),
            provided: output.len(),
        });
    }
    output[..bytes.len()].copy_from_slice(&bytes);
    Ok(bytes.len())
}

fn parse_u64(value: &str, name: &'static str) -> Result<u64, BerError> {
    value.parse().map_err(|_| BerError::InvalidParameter(name))
}

fn parse_f64(value: &str, name: &'static str) -> Result<f64, BerError> {
    value.parse().map_err(|_| BerError::InvalidParameter(name))
}

pub fn parse_cli(args: &[&str]) -> Result<SweepSpec, BerError> {
    parse_args(args, false).map(|(spec, _)| spec)
}

fn parse_args(args: &[&str], allow_target: bool) -> Result<(SweepSpec, Option<f64>), BerError> {
    if args.first().copied() != Some("ber") {
        return Err(BerError::InvalidParameter("command"));
    }
    let mut seed = None;
    let mut modulation = None;
    let mut start_db = None;
    let mut stop_db = None;
    let mut step_db = None;
    let mut max_bits = None;
    let mut max_errors = None;
    let mut target = None;
    let mut index = 1;
    while index < args.len() {
        let key = args[index];
        let value = *args
            .get(index + 1)
            .ok_or(BerError::InvalidParameter("argument"))?;
        match key {
            "--seed" => seed = Some(parse_u64(value, "seed")?),
            "--mod" => modulation = Some(Modulation::parse(value)?),
            "--start" => start_db = Some(parse_f64(value, "start")?),
            "--stop" => stop_db = Some(parse_f64(value, "stop")?),
            "--step" => step_db = Some(parse_f64(value, "step")?),
            "--bits" => max_bits = Some(parse_u64(value, "bits")?),
            "--errors" => max_errors = Some(parse_u64(value, "errors")?),
            "--target" if allow_target => {
                let probability = parse_f64(value, "target")?;
                if !(0.0..=1.0).contains(&probability) {
                    return Err(BerError::InvalidParameter("target"));
                }
                target = Some(probability);
            }
            _ => return Err(BerError::InvalidParameter("argument")),
        }
        index += 2;
    }
    let spec = SweepSpec {
        seed: seed.ok_or(BerError::InvalidParameter("seed"))?,
        modulation: modulation.ok_or(BerError::InvalidParameter("modulation"))?,
        start_db: start_db.ok_or(BerError::InvalidParameter("start"))?,
        stop_db: stop_db.ok_or(BerError::InvalidParameter("stop"))?,
        step_db: step_db.ok_or(BerError::InvalidParameter("step"))?,
        max_bits: max_bits.ok_or(BerError::InvalidParameter("bits"))?,
        max_errors: max_errors.ok_or(BerError::InvalidParameter("errors"))?,
    };
    validate_sweep(spec)?;
    Ok((spec, target))
}

fn format_target_report(report: PointReport, target: f64) -> String {
    const Z: f64 = 1.959_963_984_540_054;
    let bits = report.bits as f64;
    let rate = report.errors as f64 / bits;
    let correction = Z * Z / bits;
    let center = (rate + correction / 2.0) / (1.0 + correction);
    let radius = Z * ((rate * (1.0 - rate) + correction / 4.0) / bits).sqrt() / (1.0 + correction);
    let (lower, upper) = match report.errors {
        0 => (0.0, correction / (1.0 + correction)),
        count if count == report.bits => (1.0 / (1.0 + correction), 1.0),
        _ => ((center - radius).max(0.0), (center + radius).min(1.0)),
    };
    let status = match target {
        _ if upper < target => "below",
        _ if lower > target => "above",
        _ => "unresolved",
    };
    let line = format_report(report);
    let counts = line.trim_end();
    format!("{counts} wilson95_nominal {lower:e} {upper:e} {status}\n")
}

/// With `--target <probability>`, appends a nominal 95% Wilson interval and
/// its relation to the target. Coverage assumes independent bits and a fixed
/// trial count, which may differ from the sweep's error-dependent stop rule.
pub fn run_cli(args: &[&str]) -> Result<Vec<u8>, BerError> {
    let (spec, target) = parse_args(args, true)?;
    let reports = run_sweep(spec)?;
    let Some(target) = target else {
        return report_bytes(&reports);
    };
    let report = reports
        .into_iter()
        .map(|row| format_target_report(row, target));
    Ok(report.collect::<String>().into_bytes())
}

#[cfg(test)]
mod tests {
    use super::{chunk_len, measure_point, noise_seed, point_noise_power, BerError, Modulation};
    use sdr_channel::random::RandomSource;

    #[test]
    fn noise_stream_differs_from_the_next_payload_stream() {
        let word = |seed| RandomSource::new(seed).next_u64();
        for seed in [0, 1, u64::MAX, 0x5344_525F_5048_5931] {
            let noise = noise_seed(seed);
            for payload in [seed, seed.wrapping_add(1)] {
                assert_ne!(noise, payload, "seed {seed}");
                assert_ne!(word(noise), word(payload), "seed {seed}");
            }
        }
    }

    #[test]
    fn point_limits_are_checked_on_direct_calls() {
        let point = |bits, errors| measure_point(1, Modulation::Qpsk, 0.0, bits, errors);
        assert_eq!(point(0, 1), Err(BerError::ImpossibleRange));
        assert_eq!(point(2, 0), Err(BerError::ImpossibleRange));
        assert_eq!(point(3, 1), Err(BerError::InvalidParameter("max_bits")));
    }

    #[test]
    fn noise_power_above_f32_range_is_rejected() {
        let expected = Err(BerError::InvalidParameter("noise power"));
        assert_eq!(point_noise_power(Modulation::Bpsk, -400.0), expected);
    }

    #[test]
    fn chunk_bits_survive_large_remaining_counts() {
        assert_eq!(chunk_len(1 << 32, 32_u32), 32);
        assert_eq!(chunk_len(6, 32_u32), 6);
    }
}
