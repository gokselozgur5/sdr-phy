use sdr_dsp::{DspBlock, Fir, Iq32, PhyError};

fn real(value: f32) -> Iq32 {
    Iq32 { re: value, im: 0.0 }
}

#[test]
fn a_short_drain_keeps_the_tail_and_a_full_drain_emits_it_once() {
    let mut fir = Fir::new(&[1.0, 2.0, 3.0]).unwrap();
    let mut first = [real(99.0)];
    assert_eq!(fir.process(&[real(1.0)], &mut first), Ok(1));
    assert_eq!(first, [real(1.0)]);

    let mut short = [real(99.0)];
    assert_eq!(
        fir.drain(&mut short),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(short, [real(99.0)]);

    let mut tail = [real(99.0); 4];
    assert_eq!(fir.drain(&mut tail), Ok(2));
    assert_eq!(tail, [2.0, 3.0, 99.0, 99.0].map(real));
    assert_eq!(fir.drain(&mut tail), Ok(0));
    assert_eq!(tail, [2.0, 3.0, 99.0, 99.0].map(real));
}

#[test]
fn a_split_recording_drains_like_explicit_zeros() {
    let taps = [0.5, -1.0, 2.0, 0.25];
    let input = [3.0, -2.0].map(real);
    let mut fir = Fir::new(&taps).unwrap();
    let mut reference = Fir::new(&taps).unwrap();
    let mut scratch = [real(0.0); 2];
    assert_eq!(fir.process(&input[..1], &mut scratch), Ok(1));
    assert_eq!(fir.process(&input[1..], &mut scratch), Ok(1));
    assert_eq!(fir.process(&[], &mut scratch), Ok(0));
    assert_eq!(reference.process(&input, &mut scratch), Ok(2));

    let mut tail = [real(99.0); 3];
    let mut expected = tail;
    assert_eq!(fir.drain(&mut tail), Ok(3));
    assert_eq!(reference.process(&[real(0.0); 3], &mut expected), Ok(3));
    assert_eq!(tail, expected);
}

#[test]
fn a_filter_without_input_has_no_tail() {
    let mut fir = Fir::new(&[1.0, 2.0]).unwrap();
    assert_eq!(fir.drain(&mut []), Ok(0));
    assert_eq!(fir.process(&[], &mut []), Ok(0));
    assert_eq!(fir.drain(&mut []), Ok(0));
    assert_eq!(fir.process(&[real(1.0)], &mut [real(0.0)]), Ok(1));
    fir.reset();
    assert_eq!(fir.drain(&mut []), Ok(0));
}

#[test]
fn input_after_a_drain_starts_a_new_recording() {
    let mut fir = Fir::new(&[1.0, 2.0]).unwrap();
    let mut output = [real(99.0)];
    for value in [5.0, 1.0] {
        assert_eq!(fir.process(&[real(value)], &mut output), Ok(1));
        assert_eq!(output, [real(value)]);
        assert_eq!(fir.drain(&mut output), Ok(1));
        assert_eq!(output, [real(2.0 * value)]);
    }
}
