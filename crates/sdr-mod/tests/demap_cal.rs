use sdr_dsp::Iq32;
use sdr_mod::ConstellationMapper;

const VARIANCE: f32 = 0.2;
const SAMPLES: u32 = 32_768;

fn random_word(state: &mut u64) -> u64 {
    // SplitMix64 keeps the offline fixture reproducible without a dependency.
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut word = *state;
    word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    word ^ (word >> 31)
}

fn noisy_symbols(mapper: &dyn ConstellationMapper) -> impl Iterator<Item = ([u8; 4], Iq32)> + '_ {
    let width = mapper.bits_per_symbol();
    let mut rng = 0x5344_525f_4341_4c31;
    let mut noise_rng = random_word(&mut rng);
    let mut uniform =
        move || ((random_word(&mut noise_rng) >> 12) as f64 + 0.5) / (1_u64 << 52) as f64;
    (0..SAMPLES).map(move |_| {
        let word = random_word(&mut rng);
        let bits = std::array::from_fn(|lane| ((word >> (63 - lane)) & 1) as u8);
        let mut symbol = [Iq32::default()];
        assert_eq!(mapper.map_bits(&bits[..width], &mut symbol), Ok(1));

        // Box-Muller with the same variance in each real component.
        let radius = (-2.0 * f64::from(VARIANCE) * uniform().ln()).sqrt();
        let (sin, cos) = (std::f64::consts::TAU * uniform()).sin_cos();
        symbol[0].re += (radius * cos) as f32;
        symbol[0].im += (radius * sin) as f32;
        (bits, symbol[0])
    })
}

#[test]
fn seeded_bpsk_noise_has_expected_component_power() {
    let mut power = Iq32::default();
    for (bits, sample) in noisy_symbols(&sdr_mod::Psk::Bpsk) {
        let clean_i = if bits[0] == 0 { 1.0 } else { -1.0 };
        power.re += (sample.re - clean_i).powi(2);
        power.im += sample.im.powi(2);
    }
    for component in [power.re, power.im] {
        assert!((component / SAMPLES as f32 - VARIANCE).abs() < 0.01);
    }
}

const MAPPERS: [(&str, &dyn ConstellationMapper); 3] = [
    ("BPSK", &sdr_mod::Psk::Bpsk),
    ("QPSK", &sdr_mod::Psk::Qpsk),
    ("16-QAM", &sdr_mod::Qam16),
];

#[derive(Clone, Copy, Debug, Default)]
struct Bin {
    count: u32,
    observed_ones: u32,
    expected_ones: f64,
}

impl Bin {
    fn calibrated(self) -> bool {
        // Two-sided Hoeffding bound with per-bin alpha = 1e-6.
        let margin = (f64::from(self.count) * 0.5 * 2e6_f64.ln()).sqrt();
        (f64::from(self.observed_ones) - self.expected_ones).abs() <= margin
    }
}

fn measure(mapper: &dyn ConstellationMapper, variance: f32, sign: f64) -> Vec<[Bin; 5]> {
    let width = mapper.bits_per_symbol();
    let mut bins = vec![[Bin::default(); 5]; width];
    let mut llrs = [0.0; 4];
    for (bits, sample) in noisy_symbols(mapper) {
        assert_eq!(mapper.demap_llr(&[sample], variance, &mut llrs), Ok(width));
        for ((&llr, bit), lane) in llrs.iter().zip(bits).zip(&mut bins) {
            assert!(llr.is_finite(), "{sample:?}: {llr}");
            let probability = (1.0 + (sign * f64::from(llr)).exp()).recip();
            let bin = &mut lane[((5.0 * probability) as usize).min(4)];
            bin.count += 1;
            bin.observed_ones += u32::from(bit);
            bin.expected_ones += probability;
        }
    }
    bins
}

#[test]
fn exact_llrs_predict_bit_one_frequencies() {
    for (name, mapper) in MAPPERS {
        for (lane, bins) in measure(mapper, VARIANCE, 1.0).into_iter().enumerate() {
            let populated = bins[1..4].iter().all(|bin| bin.count >= 128);
            assert!(populated, "{name} lane {lane} lacks coverage: {bins:?}");
            let calibrated = bins.into_iter().all(Bin::calibrated);
            assert!(calibrated, "{name} lane {lane} is miscalibrated: {bins:?}");
        }
    }
}

#[test]
fn confidence_bound_rejects_sign_and_variance_errors() {
    for (name, mapper) in MAPPERS {
        for (fault, variance, sign) in [("sign", VARIANCE, -1.0), ("variance", 2.0 * VARIANCE, 1.0)]
        {
            for (lane, bins) in measure(mapper, variance, sign).into_iter().enumerate() {
                assert!(
                    !bins.into_iter().all(Bin::calibrated),
                    "{name} lane {lane}: undetected {fault} error, {bins:?}"
                );
            }
        }
    }
}
