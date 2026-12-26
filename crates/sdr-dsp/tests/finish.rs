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
