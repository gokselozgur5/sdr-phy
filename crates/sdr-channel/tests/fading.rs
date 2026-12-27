use sdr_channel::fading::{DelayedPath, RicianChannel};
use sdr_dsp::{DspBlock, Iq32, PhyError};

const SEED: u64 = 0x5344_525F_5048_5931;
const PATHS: [DelayedPath; 2] = [
    DelayedPath {
        delay: 0,
        power: 1.0,
    },
    DelayedPath {
        delay: 2,
        power: 0.25,
    },
];

#[test]
fn impulse_matches_known_taps_and_average_path_power() {
    let mut channel = RicianChannel::new(SEED, 3.0, &PATHS).unwrap();
    let taps = channel.gains().to_vec();
    let impulse = [
        Iq32 { re: 1.0, im: 0.0 },
        Iq32::default(),
        Iq32::default(),
        Iq32::default(),
    ];
    let mut output = [Iq32::default(); 4];
    assert_eq!(channel.process(&impulse, &mut output).unwrap(), 4);
    assert_eq!(output[0], taps[0]);
    assert_eq!(output[1], Iq32::default());
    assert_eq!(output[2], taps[1]);
    assert_eq!(output[3], Iq32::default());

    let (mut power0, mut power1) = (0.0, 0.0);
    for seed in 0..4096 {
        let drawn = RicianChannel::new(seed, 3.0, &PATHS).unwrap();
        power0 += f64::from(drawn.gains()[0].norm_sqr());
        power1 += f64::from(drawn.gains()[1].norm_sqr());
    }
    assert!((power0 / 4096.0 - 1.0).abs() < 0.08);
    assert!((power1 / 4096.0 - 0.25).abs() < 0.04);
}

#[test]
fn chunks_keep_delayed_samples_and_direct_path_limit_is_identity() {
    let input = [
        Iq32 { re: 0.5, im: -0.25 },
        Iq32 { re: -1.0, im: 0.75 },
        Iq32 { re: 0.25, im: 0.5 },
        Iq32 { re: -0.5, im: -0.5 },
        Iq32 { re: 1.0, im: 0.0 },
    ];
    let mut whole = RicianChannel::new(SEED, 3.0, &PATHS).unwrap();
    let mut chunked = RicianChannel::new(SEED, 3.0, &PATHS).unwrap();
    let mut expected = [Iq32::default(); 5];
    let mut split = [Iq32::default(); 5];
    assert_eq!(whole.process(&input, &mut expected).unwrap(), 5);
    assert_eq!(chunked.process(&input[..2], &mut split[..2]).unwrap(), 2);
    assert_eq!(chunked.process(&input[2..], &mut split[2..]).unwrap(), 3);
    assert_eq!(split, expected);

    let direct = [DelayedPath {
        delay: 0,
        power: 1.0,
    }];
    let mut los = RicianChannel::new(SEED, f32::INFINITY, &direct).unwrap();
    let mut output = [Iq32::default(); 5];
    assert_eq!(los.process(&input, &mut output).unwrap(), 5);
    assert_eq!(output, input);

    let mut live = RicianChannel::new(SEED, 3.0, &PATHS).unwrap();
    let sentinel = Iq32 { re: 7.0, im: 8.0 };
    let mut held = [sentinel; 5];
    assert_eq!(
        live.process(&input, &mut held[..2]),
        Err(PhyError::BufferTooSmall {
            required: 5,
            provided: 2,
        })
    );
    assert_eq!(held, [sentinel; 5]);
    assert_eq!(live.process(&input, &mut held).unwrap(), 5);
    assert_eq!(held, expected);
}

/// Component means and variances of both path gains over 4096 seeds.
fn gain_moments(k_factor: f32) -> [[(f64, f64); 2]; 2] {
    let paths = [(0, 1.0), (1, 0.25)].map(|(delay, power)| DelayedPath { delay, power });
    let mut sums = [[(0.0, 0.0); 2]; 2];
    for seed in 0..4096 {
        let drawn = RicianChannel::new(seed, k_factor, &paths).unwrap();
        for (path, gain) in sums.iter_mut().zip(drawn.gains()) {
            for (sum, value) in path.iter_mut().zip([gain.re, gain.im]) {
                sum.0 += f64::from(value);
                sum.1 += f64::from(value) * f64::from(value);
            }
        }
    }
    sums.map(|path| {
        path.map(|(sum, squares)| {
            let mean = sum / 4096.0;
            (mean, squares / 4096.0 - mean * mean)
        })
    })
}

#[test]
fn rician_gains_match_the_line_of_sight_and_scatter_model() {
    let [[re, im], [later_re, later_im]] = gain_moments(3.0);
    assert!((re.0 - 0.75_f64.sqrt()).abs() < 0.02, "mean re {}", re.0);
    assert!(im.0.abs() < 0.02, "mean im {}", im.0);
    assert!((re.1 - 0.125).abs() < 0.02, "variance re {}", re.1);
    assert!((im.1 - 0.125).abs() < 0.02, "variance im {}", im.1);
    assert!(later_re.0.abs() < 0.02, "later mean re {}", later_re.0);
    assert!(later_im.0.abs() < 0.02, "later mean im {}", later_im.0);
}

#[test]
fn rician_gain_limits_drop_the_mean_or_the_scatter() {
    // The K = 0 mean has a standard error of 0.011, hence the wider bound.
    let [[re, im], _] = gain_moments(0.0);
    assert!(re.0.abs() < 0.04, "mean re {}", re.0);
    assert!(im.0.abs() < 0.04, "mean im {}", im.0);

    let [[re, im], _] = gain_moments(f32::INFINITY);
    assert_eq!((re, im), ((1.0, 0.0), (0.0, 0.0)));
}
