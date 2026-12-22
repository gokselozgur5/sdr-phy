use sdr_channel::fading::{FractionalPath, RicianChannel};
use sdr_dsp::{DspBlock, Iq32};

fn tone(phase: f32) -> Iq32 {
    Iq32 {
        re: phase.cos(),
        im: phase.sin(),
    }
}

#[test]
fn half_sample_echo_matches_the_analytic_phase() {
    let path = FractionalPath {
        delay: 0,
        fraction: 0.5,
        power: 1.0,
    };
    let mut channel = RicianChannel::new_fractional(0, f32::INFINITY, &[path]).unwrap();
    let radians_per_sample = 0.1;
    let input: Vec<_> = (0..32)
        .map(|n| tone(n as f32 * radians_per_sample))
        .collect();
    let mut actual = vec![Iq32::default(); input.len()];
    assert_eq!(channel.process(&input, &mut actual).unwrap(), input.len());
    for (n, sample) in actual.iter().enumerate().skip(1) {
        let expected = tone((n as f32 - 0.5) * radians_per_sample);
        // Linear interpolation attenuates the tone by cos(0.05).
        assert!(
            (sample.re - expected.re).powi(2) + (sample.im - expected.im).powi(2)
                < 0.0013_f32.powi(2)
        );
    }
}
