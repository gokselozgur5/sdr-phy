use sdr_channel::fading::{FractionalPath, RicianChannel};
use sdr_channel::noise::AwgnChannel;
use sdr_channel::phase::PhaseNoise;
use sdr_channel::skew::SampleSkew;
use sdr_dsp::{DspBlock, Iq32};

fn input() -> [Iq32; 16] {
    std::array::from_fn(|n| Iq32 {
        re: ((n * 7 % 11) as f32 - 4.0) / 8.0,
        im: ((n * 5 % 13) as f32 - 9.0) / 16.0,
    })
}

fn apply(stage: &mut impl DspBlock<In = Iq32, Out = Iq32>, chunk: &[Iq32]) -> Vec<Iq32> {
    let mut output = vec![Iq32::default(); 2 * chunk.len() + 2];
    let written = stage.process(chunk, &mut output).unwrap();
    output.truncate(written);
    output
}

/// Runs fading, phase noise, AWGN and sample skew, cycling through `schedule`.
fn composite(schedule: &[usize]) -> Vec<Iq32> {
    let path = |delay, fraction, power| FractionalPath {
        delay,
        fraction,
        power,
    };
    let paths = [path(0, 0.0, 0.75), path(1, 0.25, 0.25)];
    let mut fading = RicianChannel::new_fractional(11, 3.0, &paths).unwrap();
    let mut phase = PhaseNoise::new(22, 1000.0, 37.0, 0.05).unwrap();
    let mut noise = AwgnChannel::new(33, 0.04).unwrap();
    let mut skew = SampleSkew::new(200_000).unwrap();
    let samples = input();
    let mut rest = &samples[..];
    let mut output = Vec::new();
    for &size in schedule.iter().cycle() {
        if rest.is_empty() {
            break;
        }
        let (chunk, tail) = rest.split_at(size.min(rest.len()));
        rest = tail;
        let faded = apply(&mut fading, chunk);
        let rotated = apply(&mut phase, &faded);
        let noisy = apply(&mut noise, &rotated);
        output.extend(apply(&mut skew, &noisy));
    }
    output
}

#[test]
fn composite_output_does_not_depend_on_chunk_schedule() {
    let whole = composite(&[16]);
    assert_eq!(composite(&[1]), whole);
    assert_eq!(composite(&[3, 0, 5, 1, 7]), whole);
}
