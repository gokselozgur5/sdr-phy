use sdr_channel::noise::AwgnChannel;
use sdr_dsp::{DspBlock, Iq32, PhyError};

fn run<const N: usize>(channel: &mut AwgnChannel) -> [(u32, u32); N] {
    let mut output = [Iq32::default(); N];
    let count = channel.process(&[Iq32::default(); N], &mut output);
    assert_eq!(count, Ok(N));
    output.map(|sample| (sample.re.to_bits(), sample.im.to_bits()))
}

#[test]
fn noise_resumes_at_the_saved_stream_position() {
    let new = || AwgnChannel::new(7, 1.0).unwrap();
    let whole = run::<3>(&mut new());
    let mut channel = new();
    run::<1>(&mut channel);
    let state = channel.checkpoint();
    assert_eq!(run::<2>(&mut channel), whole[1..]);
    channel.restore(&state).unwrap();
    assert_eq!(run::<2>(&mut channel), whole[1..]);
}

#[test]
fn noise_rejects_other_settings_without_changes() {
    let mut source = AwgnChannel::new(7, 1.0).unwrap();
    run::<1>(&mut source);
    let state = source.checkpoint();
    for (seed, power) in [(8, 1.0), (7, 2.0)] {
        let new = || AwgnChannel::new(seed, power).unwrap();
        let (mut target, mut control) = (new(), new());
        run::<1>(&mut target);
        run::<1>(&mut control);
        let refused = Err(PhyError::InvalidParameter("checkpoint"));
        assert_eq!(target.restore(&state), refused);
        assert_eq!(run::<2>(&mut target), run::<2>(&mut control));
    }
}

#[test]
fn zero_power_checkpoint_round_trips() {
    let mut channel = AwgnChannel::new(7, 0.0).unwrap();
    let state = channel.checkpoint();
    assert_eq!(channel.restore(&state), Ok(()));
    assert_eq!(run::<2>(&mut channel), [(0, 0); 2]);
}
