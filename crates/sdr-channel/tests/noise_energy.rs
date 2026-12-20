use sdr_channel::noise_energy::NoiseEnergy;
use sdr_dsp::{Iq32, PhyError, PowerSum};

fn total_energy(samples: &[Iq32]) -> f64 {
    let mut sum = PowerSum::new();
    sum.accumulate(samples).unwrap();
    sum.total()
}

fn oversampled_bpsk() -> Vec<Iq32> {
    let mut samples = Vec::with_capacity(32);
    for bit in 0..8 {
        let polarity = if bit % 2 == 0 { 0.5 } else { -0.5 };
        samples.extend(std::iter::repeat_n(
            Iq32 {
                re: polarity,
                im: 0.0,
            },
            4,
        ));
    }
    samples
}

fn coded_qpsk() -> Vec<Iq32> {
    let scale = 0.5_f32;
    let mut samples = Vec::with_capacity(16);
    for symbol in 0..8 {
        let re = if symbol % 2 == 0 { scale } else { -scale };
        let im = if symbol % 4 < 2 { scale } else { -scale };
        samples.extend(std::iter::repeat_n(Iq32 { re, im }, 2));
    }
    samples
}

#[test]
fn equal_bit_energy_fixtures_share_sample_noise_power() {
    let bpsk = oversampled_bpsk();
    let qpsk = coded_qpsk();
    let bpsk_map = NoiseEnergy::new(1, 1.0, 4).unwrap();
    let qpsk_map = NoiseEnergy::new(2, 0.5, 2).unwrap();
    let bpsk_eb = total_energy(&bpsk) / 8.0;
    let qpsk_eb = total_energy(&qpsk) / 8.0;
    assert!((bpsk_eb - 1.0).abs() < 1e-6);
    assert!((qpsk_eb - 1.0).abs() < 1e-6);
    assert!((bpsk_map.bit_energy(&bpsk).unwrap() - bpsk_eb).abs() < 1e-6);
    assert!((qpsk_map.bit_energy(&qpsk).unwrap() - qpsk_eb).abs() < 1e-6);
    let bpsk_n0 = bpsk_map.sample_noise_power(bpsk_eb, 0.0).unwrap();
    let qpsk_n0 = qpsk_map.sample_noise_power(qpsk_eb, 0.0).unwrap();
    assert_eq!(bpsk_n0, qpsk_n0);
    assert!((f64::from(bpsk_n0) - 1.0).abs() < 1e-6);
}

#[test]
fn rate_and_oversampling_apply_once_and_impossible_rates_fail() {
    let qpsk = coded_qpsk();
    let map = NoiseEnergy::new(2, 0.5, 2).unwrap();
    let energy = total_energy(&qpsk);
    let once = energy / (8.0 * 2.0 * 0.5);
    let doubled_rate = energy / (8.0 * 2.0 * 0.5 * 0.5);
    let doubled_sps = energy / (16.0 * 2.0 * 0.5);
    assert!((map.bit_energy(&qpsk).unwrap() - once).abs() < 1e-6);
    assert!((once - doubled_rate).abs() > 0.1);
    assert!((once - doubled_sps).abs() > 0.1);

    for rate in [0.0, -0.5, 1.5, f32::NAN, f32::INFINITY] {
        assert_eq!(
            NoiseEnergy::new(2, rate, 2),
            Err(PhyError::InvalidParameter("coding_rate"))
        );
    }
}
