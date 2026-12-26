use sdr_channel::skew::SampleSkew;
use sdr_dsp::{DspBlock, Iq32, PhyError};

const PPM: i32 = 200_000;

fn ramp() -> Vec<Iq32> {
    (1..=7u8)
        .map(|value| Iq32 {
            re: f32::from(value),
            im: -f32::from(value),
        })
        .collect()
}

fn run(skew: &mut SampleSkew, input: &[Iq32]) -> Vec<Iq32> {
    let mut output = vec![Iq32::default(); 2 * input.len()];
    let count = skew.process(input, &mut output).unwrap();
    output.truncate(count);
    output
}

#[test]
fn skew_resumes_with_the_saved_clock_and_previous_sample() {
    let input = ramp();
    let mut original = SampleSkew::new(PPM).unwrap();
    run(&mut original, &input[..3]);
    let state = original.checkpoint();
    let mut resumed = SampleSkew::new(PPM).unwrap();
    resumed.restore(&state).unwrap();
    let expected = run(&mut original, &input[3..]);
    assert_eq!(run(&mut resumed, &input[3..]), expected);
}

#[test]
fn skew_rejects_other_drift_without_changes() {
    let input = ramp();
    let mut source = SampleSkew::new(PPM).unwrap();
    run(&mut source, &input[..3]);
    let new = || SampleSkew::new(-PPM).unwrap();
    let (mut target, mut control) = (new(), new());
    run(&mut target, &input[..2]);
    run(&mut control, &input[..2]);
    let refused = Err(PhyError::InvalidParameter("checkpoint"));
    assert_eq!(target.restore(&source.checkpoint()), refused);
    assert_eq!(
        run(&mut target, &input[2..]),
        run(&mut control, &input[2..])
    );
}
