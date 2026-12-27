//! Allocation gate for the steady state and reset paths of the channel blocks.

#![forbid(unsafe_code)]

use allocation_counter::measure;
use sdr_channel::fading::{DelayedPath, RicianChannel};
use sdr_channel::noise::AwgnChannel;
use sdr_channel::phase::PhaseNoise;
use sdr_channel::skew::SampleSkew;
use sdr_dsp::{DspBlock, Iq32, PhyError};
use std::hint::black_box;

const LEN: usize = 129;

#[test]
fn counter_detects_allocation() {
    let _ = measure(|| {});
    let control = measure(|| {
        let samples = vec![black_box(1.0_f32); 128];
        black_box(samples.as_slice());
        drop(samples);
    });

    assert!(control.count_total > 0, "{control:?}");
}

#[test]
fn steady_state_and_reset_do_not_allocate() -> Result<(), PhyError> {
    let input = [Iq32 { re: 0.5, im: -0.25 }; LEN];
    let mut output = [Iq32::default(); LEN * 2];
    let paths = [(0, 0.75), (3, 0.25)].map(|(delay, power)| DelayedPath { delay, power });
    let mut rician = RicianChannel::new(7, 4.0, &paths)?;
    gate(&mut rician, &input, &mut output, RicianChannel::reset)?;
    assert_eq!(rician.gains(), RicianChannel::new(7, 4.0, &paths)?.gains());

    let mut awgn = AwgnChannel::new(7, 0.1)?;
    gate(&mut awgn, &input, &mut output, AwgnChannel::reset)?;
    let mut phase = PhaseNoise::new(7, 48_000.0, 100.0, 0.01)?;
    gate(&mut phase, &input, &mut output, PhaseNoise::reset)?;
    let mut skew = SampleSkew::new(333)?;
    gate(&mut skew, &input, &mut output, DspBlock::reset)?;
    Ok(())
}

fn gate<B: DspBlock<In = Iq32, Out = Iq32>>(
    block: &mut B,
    input: &[Iq32],
    output: &mut [Iq32],
    reset: fn(&mut B),
) -> Result<(), PhyError> {
    let _ = measure(|| {});
    let mut result = Ok(0);
    let steady = measure(|| {
        for _ in 0..100 {
            result = result.and_then(|_| block.process(black_box(input), output));
        }
    });
    result?;
    let restart = measure(|| reset(block));
    assert_eq!(steady.count_total, 0, "process: {steady:?}");
    assert_eq!(restart.count_total, 0, "reset: {restart:?}");
    Ok(())
}
