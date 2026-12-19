use sdr_dsp::{DspBlock, Iq32, PhyError};
use sdr_sync::preamble::{PreambleDetector, PreamblePeak};

const SILENCE: Iq32 = Iq32 { re: 0.0, im: 0.0 };
const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };
const I: Iq32 = Iq32 { re: 0.0, im: 1.0 };
const REFERENCE: [Iq32; 4] = [ONE, I, ONE, ONE];
const SENTINEL: PreamblePeak = PreamblePeak {
    start: u64::MAX,
    score: 0.0,
};

#[test]
fn finds_burst_split_across_three_chunks_after_short_output() {
    let mut detector = PreambleDetector::new(&REFERENCE, 0.99).unwrap();
    let mut output = [SENTINEL];
    assert_eq!(
        detector.process(&[SILENCE, SILENCE, ONE], &mut output),
        Ok(0)
    );
    assert_eq!(detector.process(&[I], &mut output), Ok(0));
    let tail = [ONE, ONE, SILENCE];
    assert_eq!(
        detector.process(&tail, &mut []),
        Err(PhyError::BufferTooSmall {
            required: 1,
            provided: 0,
        })
    );
    assert_eq!(detector.process(&tail, &mut output), Ok(1));
    assert_eq!((output[0].start, output[0].score), (2, 1.0));
}

#[test]
fn rejects_silence_and_keeps_the_first_tied_peak() {
    let mut detector = PreambleDetector::new(&REFERENCE, 1.0).unwrap();
    let mut output = [SENTINEL];
    assert_eq!(detector.process(&[SILENCE; 6], &mut output), Ok(0));
    assert_eq!(output, [SENTINEL]);
    let repeated = [REFERENCE, REFERENCE].concat();
    assert_eq!(detector.process(&repeated, &mut output), Ok(1));
    assert_eq!((output[0].start, output[0].score), (6, 1.0));
    assert_eq!(detector.process(&REFERENCE, &mut []), Ok(0));
}
