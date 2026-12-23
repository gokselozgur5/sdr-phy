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
