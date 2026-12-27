#![forbid(unsafe_code)]

use std::f64::consts::TAU;

const SEED: u64 = 0x5344_525F_5048_5931;

// SplitMix64 and Box-Muller, independent of the modem and codec.
struct Samples(u64);

impl Samples {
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

    fn normal_pair(&mut self) -> [f64; 2] {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let (sin, cos) = (TAU * self.uniform()).sin_cos();
        [radius * cos, radius * sin]
    }
}

#[test]
fn channel_samples_are_reproducible_and_finite() {
    let mut first = Samples(SEED);
    let mut second = Samples(SEED);
    for _ in 0..32 {
        assert_eq!(first.next(), second.next());
        let uniform = first.uniform();
        assert!((0.0..1.0).contains(&uniform) && uniform > 0.0);
        assert_eq!(uniform, second.uniform());
        let pair = first.normal_pair();
        assert!(pair.into_iter().all(f64::is_finite));
        assert_eq!(pair, second.normal_pair());
    }
}

const PAYLOAD_BYTES: usize = 128;
const PAYLOAD_BITS: usize = 8 * PAYLOAD_BYTES;
const HEADER_BITS: usize = 32;
const FRAME_BYTES: usize = PAYLOAD_BYTES + 8;
const FRAME_BITS: usize = 8 * FRAME_BYTES;
const CODED_BITS: usize = 2 * (FRAME_BITS + 6);

fn byte_bits(byte: u8) -> [u8; 8] {
    std::array::from_fn(|index| (byte >> (7 - index)) & 1)
}

fn encode_payload(payload: &[u8; PAYLOAD_BYTES]) -> Result<[u8; CODED_BITS], sdr_dsp::PhyError> {
    let mut frame = [0; FRAME_BYTES];
    assert_eq!(sdr_fec::encode_frame(payload, &mut frame)?, FRAME_BYTES);

    let mut bits = [0; FRAME_BITS];
    for (output, byte) in bits.as_chunks_mut::<8>().0.iter_mut().zip(frame) {
        output.copy_from_slice(&byte_bits(byte));
    }

    let mut encoder = sdr_fec::ConvolutionalEncoder::new();
    let mut coded = [0; CODED_BITS];
    let (body, tail) = coded.split_at_mut(2 * FRAME_BITS);
    assert_eq!(encoder.encode(&bits, body)?, body.len());
    assert_eq!(encoder.terminate(tail)?, tail.len());
    Ok(coded)
}

#[test]
fn noiseless_frame_recovers_payload_at_the_header_boundary() -> Result<(), sdr_dsp::PhyError> {
    let payload = std::array::from_fn(|index| (index * 29) as u8);
    let soft = encode_payload(&payload)?.map(|bit| if bit == 0 { -32 } else { 32 });
    let mut decoded = [2; FRAME_BITS + 1];

    assert_eq!(
        sdr_fec::decode_terminated(&soft, CODED_BITS / 2, &mut decoded)?,
        FRAME_BITS
    );
    let decisions = &decoded[HEADER_BITS..HEADER_BITS + PAYLOAD_BITS];
    for (actual, byte) in decisions.as_chunks::<8>().0.iter().zip(payload) {
        assert_eq!(actual, &byte_bits(byte));
    }
    assert_eq!(decoded[FRAME_BITS], 2);
    Ok(())
}

fn noise_sigma(eb_n0_db: f64) -> f64 {
    // Each QPSK symbol has energy 2 and carries two coded bits. The
    // payload rate includes the coded header, CRC and termination bits.
    let rate = PAYLOAD_BITS as f64 / CODED_BITS as f64;
    let eb_n0 = 10_f64.powf(eb_n0_db / 10.0);
    (0.5 / (rate * eb_n0)).sqrt()
}

fn quantized_llr(bit: u8, noise: f64, sigma: f64) -> i8 {
    let received = (2.0 * f64::from(bit) - 1.0) + sigma * noise;
    let llr = 2.0 * received / sigma.powi(2);
    // Modem likelihoods are positive for zero, so negate for the product quantizer.
    sdr_fec::quantize_likelihood(-llr as f32).unwrap()
}

fn transmit(coded: [u8; CODED_BITS], sigma: f64, samples: &mut Samples) -> [i8; CODED_BITS] {
    let mut soft = [0; CODED_BITS];
    for (bits, output) in coded
        .as_chunks::<2>()
        .0
        .iter()
        .zip(soft.as_chunks_mut::<2>().0.iter_mut())
    {
        let [i, q] = samples.normal_pair();
        output[0] = quantized_llr(bits[0], i, sigma);
        output[1] = quantized_llr(bits[1], q, sigma);
    }
    soft
}

#[test]
fn qpsk_channel_accounts_for_overhead_and_preserves_soft_sign() {
    // At 0 dB, N0 is the transmitted frame energy per payload bit.
    let sigma = noise_sigma(0.0);
    let frame_energy = CODED_BITS as f64;
    assert!((2.0 * sigma.powi(2) - frame_energy / PAYLOAD_BITS as f64).abs() < 1e-12);
    assert_eq!(quantized_llr(0, 1.0, 1.0), 0);
    assert_eq!(quantized_llr(0, 0.0, 1.0), -8);
    assert_eq!(quantized_llr(1, 0.0, 1.0), 8);
    assert_eq!(quantized_llr(0, -100.0, 1.0), -127);
    assert_eq!(quantized_llr(1, 100.0, 1.0), 127);
    let soft = transmit([0; CODED_BITS], sigma, &mut Samples(SEED));
    assert!(soft.iter().any(|&decision| decision < 0));
    assert!(soft.iter().any(|&decision| decision > 0));
}

const TARGET_BER: f64 = 1e-5;

fn uncoded_reference_db() -> f64 {
    // Coherent, perfectly synchronized Gray QPSK in AWGN, with no overhead.
    // BER = Q(sqrt(2 * Eb/N0)), where Q is the standard normal upper tail.
    // Invert that relation over a bracket containing the target crossing.
    let (mut low, mut high) = (0.0, 20.0);
    for _ in 0..40 {
        let mid = (low + high) * 0.5;
        let x = (2.0 * 10_f64.powf(mid / 10.0)).sqrt();
        let step = 10.0 / 4096.0;
        let tail: f64 = (0..4096)
            .map(|index| {
                let z = x + (f64::from(index) + 0.5) * step;
                (-0.5 * z * z).exp()
            })
            .sum();
        if tail * step / TAU.sqrt() > TARGET_BER {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) * 0.5
}

#[test]
fn uncoded_reference_matches_the_normal_quantile() {
    let quantile = 4.264_890_793_923_841_f64;
    let expected_db = 10.0 * (quantile.powi(2) / 2.0).log10();
    assert!((uncoded_reference_db() - expected_db).abs() < 1e-5);
}

#[derive(Debug, PartialEq, Eq)]
struct BitError {
    frame: usize,
    bit: usize,
}

#[derive(Default)]
struct ErrorCounts {
    bits: usize,
    frames: usize,
    first: Option<BitError>,
}

impl ErrorCounts {
    fn record(&mut self, frame: usize, payload: &[u8; PAYLOAD_BYTES], decoded: &[u8]) {
        let before = self.bits;
        let decisions = &decoded[HEADER_BITS..HEADER_BITS + PAYLOAD_BITS];
        for (bit, (expected, &actual)) in payload
            .iter()
            .copied()
            .flat_map(byte_bits)
            .zip(decisions)
            .enumerate()
        {
            if expected != actual {
                self.bits += 1;
                self.first.get_or_insert(BitError { frame, bit });
            }
        }
        self.frames += usize::from(self.bits > before);
    }
}

#[test]
fn payload_errors_count_once_per_affected_frame() {
    let mut counts = ErrorCounts::default();
    let mut decoded = [1; FRAME_BITS];
    decoded[HEADER_BITS..HEADER_BITS + PAYLOAD_BITS].fill(0);
    counts.record(0, &[0; PAYLOAD_BYTES], &decoded);
    decoded[HEADER_BITS..HEADER_BITS + 2].fill(1);
    counts.record(1, &[0; PAYLOAD_BYTES], &decoded);
    assert_eq!((counts.bits, counts.frames), (2, 1));
    let first = counts.first.unwrap();
    assert_eq!((first.frame, first.bit), (1, 0));
}

fn wilson_95(errors: usize, trials: usize) -> (f64, f64) {
    let n = trials as f64;
    let p = errors as f64 / n;
    let z = 1.959_963_984_540_054_f64;
    let z2 = z * z;
    let denominator = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denominator;
    let radius = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denominator;
    ((center - radius).max(0.0), (center + radius).min(1.0))
}

#[test]
fn confidence_interval_keeps_uncertainty_with_zero_errors() {
    let (lower, upper) = wilson_95(0, 768);
    assert!(lower.abs() < 1e-12);
    assert!((0.0049..0.0050).contains(&upper));
    let (lower, upper) = wilson_95(768, 768);
    assert!((0.9950..0.9951).contains(&lower));
    assert!((upper - 1.0).abs() < 1e-12);
}

const FRAMES: usize = 768;
const LIMIT_DB: f64 = 4.8;
const MIN_GAIN_DB: f64 = 4.2;

type Decoder = fn(&[i8; CODED_BITS], &mut [u8; FRAME_BITS]) -> Result<usize, sdr_dsp::PhyError>;

fn decode_block(
    soft: &[i8; CODED_BITS],
    decoded: &mut [u8; FRAME_BITS],
) -> Result<usize, sdr_dsp::PhyError> {
    sdr_fec::decode_terminated(soft, CODED_BITS / 2, decoded)
}

fn decode_streaming(
    soft: &[i8; CODED_BITS],
    decoded: &mut [u8; FRAME_BITS],
) -> Result<usize, sdr_dsp::PhyError> {
    let mut decoder = sdr_fec::StreamingViterbi::new(96)?;
    let written = decoder.push(soft, decoded)?;
    Ok(written + decoder.flush(&mut decoded[written..])?)
}

fn measure(eb_n0_db: f64, decode: Decoder) -> ErrorCounts {
    let sigma = noise_sigma(eb_n0_db);
    let mut samples = Samples(SEED);
    let mut counts = ErrorCounts::default();
    for frame in 0..FRAMES {
        let payload = std::array::from_fn(|_| samples.next() as u8);
        let context = || format!("seed {SEED:#018x}, Eb/N0 {eb_n0_db} dB, frame {frame}");
        let coded = encode_payload(&payload).unwrap_or_else(|error| {
            panic!("Encoding failed at {}: {error:?}", context());
        });
        let soft = transmit(coded, sigma, &mut samples);
        let mut decoded = [2; FRAME_BITS];
        let written = decode(&soft, &mut decoded)
            .unwrap_or_else(|error| panic!("Decoding failed at {}: {error:?}", context()));
        assert_eq!(written, FRAME_BITS, "Decoded length at {}", context());
        counts.record(frame, &payload, &decoded);
    }
    counts
}

fn measure_and_report(eb_n0_db: f64, decode: Decoder) -> f64 {
    // Reuse the same seeded payload and noise draws at each SNR.
    let counts = measure(eb_n0_db, decode);
    let bits = FRAMES * PAYLOAD_BITS;
    let ber = counts.bits as f64 / bits as f64;
    let fer = counts.frames as f64 / FRAMES as f64;
    let (bit_low, bit_high) = wilson_95(counts.bits, bits);
    let (frame_low, frame_high) = wilson_95(counts.frames, FRAMES);

    // Decoded errors can cluster within a frame, so the bit interval is
    // descriptive. The frame interval uses independent frame trials.
    eprintln!(
        "Seed {SEED:#018x}, payload Eb/N0 {eb_n0_db:.1} dB: \
         BER {ber:.3e} ({}/{bits}), descriptive bit interval [{bit_low:.3e}, {bit_high:.3e}]; \
         payload FER {fer:.3e} ({}/{FRAMES} independent frames), \
         frame interval [{frame_low:.3e}, {frame_high:.3e}] (95% Wilson intervals)",
        counts.bits, counts.frames
    );
    if let Some(BitError { frame, bit }) = counts.first {
        eprintln!(
            "First mismatch at {eb_n0_db:.1} dB: frame {frame}, payload bit {bit} (zero-based)"
        );
    }
    ber
}

#[test]
fn soft_viterbi_meets_payload_ber_and_gain_targets() {
    measure_and_report(2.0, decode_block);
    let ber = measure_and_report(LIMIT_DB, decode_block);
    assert!(
        ber <= TARGET_BER,
        "Seed {SEED:#018x}: observed payload BER {ber:.3e} exceeds {TARGET_BER:.3e} at {LIMIT_DB} dB"
    );

    let reference_db = uncoded_reference_db();
    let gain_db = reference_db - LIMIT_DB;
    eprintln!(
        "Coherent uncoded Gray QPSK in AWGN at BER {TARGET_BER:.0e}: {reference_db:.4} dB; \
         measured passing point {LIMIT_DB} dB, gain at least {gain_db:.4} dB"
    );
    assert!(
        gain_db >= MIN_GAIN_DB,
        "Measured gain {gain_db:.4} dB is below the required {MIN_GAIN_DB} dB"
    );
    measure_and_report(6.0, decode_block);
}

#[test]
fn streaming_viterbi_meets_the_ber_target() {
    let ber = measure_and_report(LIMIT_DB, decode_streaming);
    assert!(
        ber <= TARGET_BER,
        "Seed {SEED:#018x}: streaming payload BER {ber:.3e} exceeds {TARGET_BER:.3e} at {LIMIT_DB} dB"
    );
}
