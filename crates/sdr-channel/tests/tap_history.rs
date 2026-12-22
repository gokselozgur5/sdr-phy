use sdr_channel::fading::{DelayedPath, FractionalPath, RicianChannel};
use sdr_dsp::{DspBlock, Iq32, PhyError};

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
    let gain = (radians_per_sample / 2.0).cos();
    for (n, sample) in actual.iter().enumerate().skip(1) {
        let expected = tone((n as f32 - 0.5) * radians_per_sample);
        assert!((sample.re - gain * expected.re).abs() < 1.0e-6);
        assert!((sample.im - gain * expected.im).abs() < 1.0e-6);
        assert!(
            (sample.re - expected.re).powi(2) + (sample.im - expected.im).powi(2)
                < 0.0013_f32.powi(2)
        );
    }
}

#[test]
fn fractional_history_survives_a_split_and_zero_fraction_matches_integer_delay() {
    let mut path = FractionalPath {
        delay: 2,
        fraction: 0.25,
        power: 1.0,
    };
    let samples = |values: [f32; 6]| values.map(|re| Iq32 { re, im: -re });
    let input = samples([2.0, 4.0, 8.0, 16.0, 32.0, 64.0]);
    let expected = samples([0.0, 0.0, 1.5, 3.5, 7.0, 14.0]);
    let mut channel = RicianChannel::new_fractional(0, f32::INFINITY, &[path]).unwrap();
    let mut actual = [Iq32::default(); 6];
    assert_eq!(channel.process(&input[..3], &mut actual[..3]).unwrap(), 3);
    let sentinel = Iq32 { re: -9.0, im: 1.0 };
    let mut short = [sentinel; 2];
    assert_eq!(
        channel.process(&input[3..], &mut short),
        Err(PhyError::BufferTooSmall {
            required: 3,
            provided: 2,
        })
    );
    assert_eq!(short, [sentinel; 2]);
    assert_eq!(channel.process(&input[3..], &mut actual[3..]).unwrap(), 3);
    assert_eq!(actual, expected);
    channel.reset();
    assert_eq!(channel.process(&input, &mut actual).unwrap(), 6);
    assert_eq!(actual, expected);

    path.fraction = 0.0;
    let mut channel = RicianChannel::new_fractional(0, f32::INFINITY, &[path]).unwrap();
    let mut integer = RicianChannel::new(
        0,
        f32::INFINITY,
        &[DelayedPath {
            delay: path.delay,
            power: path.power,
        }],
    )
    .unwrap();
    let mut integer_output = [Iq32::default(); 6];
    channel.process(&input, &mut actual).unwrap();
    integer.process(&input, &mut integer_output).unwrap();
    assert_eq!(integer_output, samples([0.0, 0.0, 2.0, 4.0, 8.0, 16.0]));
    assert_eq!(actual, integer_output);
}
