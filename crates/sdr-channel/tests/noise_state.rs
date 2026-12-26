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
