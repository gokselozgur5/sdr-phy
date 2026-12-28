use sdr_channel::noise::AwgnChannel;
use sdr_channel::noise_energy::NoiseEnergy;
use sdr_dsp::{DspBlock, Iq32, PhyError};

const SEED: u64 = 0x5344_525F_5048_5931;
const CORPUS: usize = 16_384;

fn moments(samples: &[Iq32]) -> (f64, f64, f64, f64) {
    let n = samples.len() as f64;
    let (mut sum_i, mut sum_q, mut sq_i, mut sq_q) = (0.0, 0.0, 0.0, 0.0);
    for sample in samples {
        let i = f64::from(sample.re);
        let q = f64::from(sample.im);
        sum_i += i;
        sum_q += q;
        sq_i += i * i;
        sq_q += q * q;
    }
    let mean_i = sum_i / n;
    let mean_q = sum_q / n;
    (
        mean_i,
        mean_q,
        sq_i / n - mean_i * mean_i,
        sq_q / n - mean_q * mean_q,
    )
}

#[test]
fn corpus_mean_and_component_variances_match_noise_power() {
    let zeros = vec![Iq32::default(); CORPUS];
    for power in [0.25_f32, 1.0, 4.0] {
        let mut channel = AwgnChannel::new(SEED, power).unwrap();
        let mut output = vec![Iq32::default(); CORPUS];
        assert_eq!(channel.process(&zeros, &mut output).unwrap(), CORPUS);
        let (mean_i, mean_q, var_i, var_q) = moments(&output);
        let expected = 0.5 * f64::from(power);
        assert!(mean_i.abs() < 0.05, "power {power} mean I {mean_i}");
        assert!(mean_q.abs() < 0.05, "power {power} mean Q {mean_q}");
        assert!(
            (var_i - expected).abs() < 0.05,
            "power {power} var I {var_i}"
        );
        assert!(
            (var_q - expected).abs() < 0.05,
            "power {power} var Q {var_q}"
        );
    }
}

#[test]
fn component_variance_is_half_the_noise_power() {
    let zeros = vec![Iq32::default(); 200_000];
    for power in [0.01_f32, 1.0, 100.0] {
        let mut channel = AwgnChannel::new(SEED, power).unwrap();
        let mut output = vec![Iq32::default(); zeros.len()];
        assert_eq!(channel.process(&zeros, &mut output).unwrap(), zeros.len());
        let (_, _, var_i, var_q) = moments(&output);
        let expected = 0.5 * f64::from(power);
        for variance in [var_i, var_q] {
            assert!(
                (variance / expected - 1.0).abs() < 0.02,
                "power {power} variance {variance}"
            );
        }
    }
}

#[test]
fn noise_power_map_matches_reference_points() {
    let map = NoiseEnergy::new(1, 1.0, 1).unwrap();
    for (ebn0_db, expected) in [(-3.0, 1.995_262_3_f32), (0.0, 1.0), (10.0, 0.1)] {
        let power = map.sample_noise_power(1.0, ebn0_db).unwrap();
        assert!(
            (power / expected - 1.0).abs() < 1e-6,
            "ebn0 {ebn0_db} power {power}"
        );
    }
}

#[test]
fn zero_noise_is_identity_and_invalid_power_is_rejected() {
    let input = [
        Iq32 { re: 0.5, im: -0.25 },
        Iq32 { re: -1.0, im: 0.75 },
        Iq32 { re: 0.0, im: 0.0 },
    ];
    let mut identity = AwgnChannel::new(SEED, 0.0).unwrap();
    let mut output = [Iq32::default(); 3];
    assert_eq!(identity.process(&input, &mut output).unwrap(), 3);
    assert_eq!(output, input);

    for power in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(matches!(
            AwgnChannel::new(SEED, power),
            Err(PhyError::InvalidParameter("noise power"))
        ));
    }

    let mut live = AwgnChannel::new(SEED, 1.0).unwrap();
    let mut twin = AwgnChannel::new(SEED, 1.0).unwrap();
    let zeros = [Iq32::default(); 8];
    let mut first = [Iq32::default(); 8];
    let mut second = [Iq32::default(); 8];
    assert!(AwgnChannel::new(SEED, -0.5).is_err());
    assert_eq!(live.process(&zeros, &mut first).unwrap(), 8);
    assert_eq!(twin.process(&zeros, &mut second).unwrap(), 8);
    assert_eq!(first, second);
}

#[test]
fn short_output_preserves_stream_state_and_reset_replays() {
    let input = [Iq32 { re: 0.1, im: -0.2 }; 4];
    let mut channel = AwgnChannel::new(SEED, 0.5).unwrap();
    let mut reference = AwgnChannel::new(SEED, 0.5).unwrap();
    let sentinel = Iq32 { re: 7.0, im: 8.0 };
    let mut output = [sentinel; 4];
    assert_eq!(
        channel.process(&input, &mut output[..2]),
        Err(PhyError::BufferTooSmall {
            required: 4,
            provided: 2,
        })
    );
    assert_eq!(output, [sentinel; 4]);
    assert_eq!(channel.process(&input, &mut output).unwrap(), 4);
    let mut expected = [sentinel; 4];
    assert_eq!(reference.process(&input, &mut expected).unwrap(), 4);
    assert_eq!(output, expected);

    channel.reset();
    let mut replay = [sentinel; 4];
    assert_eq!(channel.process(&input, &mut replay).unwrap(), 4);
    assert_eq!(replay, expected);
}
