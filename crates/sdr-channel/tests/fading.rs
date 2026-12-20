use sdr_channel::fading::{DelayedPath, RicianChannel};
use sdr_dsp::{DspBlock, Iq32};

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
