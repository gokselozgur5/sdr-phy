use sdr_dsp::{DspBlock, Fir, Iq32, PhyError};

fn real(value: f32) -> Iq32 {
    Iq32 { re: value, im: 0.0 }
}

#[test]
fn a_switch_applies_the_new_taps_to_the_retained_history() {
    let mut fir = Fir::new(&[1.0, 0.0]).unwrap();
    let mut output = [real(0.0); 2];
    assert_eq!(fir.process(&[1.0, 2.0].map(real), &mut output), Ok(2));
    assert_eq!(output, [1.0, 2.0].map(real));
    assert_eq!(fir.switch_taps(&[0.0, 1.0]), Ok(()));
    assert_eq!(fir.process(&[3.0, 4.0].map(real), &mut output), Ok(2));
    assert_eq!(output, [2.0, 3.0].map(real));
}

#[test]
fn a_midstream_switch_matches_direct_convolution() {
    let banks = [[0.5, -1.0, 2.0], [-0.25, 3.0, 1.5]];
    let input = [
        (1.0, -2.0),
        (3.0, 0.5),
        (-1.0, 4.0),
        (2.0, 2.0),
        (0.5, -3.0),
    ]
    .map(|(re, im)| Iq32 { re, im });
    let boundary = 2;
    let mut fir = Fir::new(&banks[0]).unwrap();
    let mut output = [real(0.0); 5];
    let (before, after) = output.split_at_mut(boundary);
    assert_eq!(fir.process(&input[..boundary], before), Ok(2));
    assert_eq!(fir.switch_taps(&banks[1]), Ok(()));
    assert_eq!(fir.process(&input[boundary..], after), Ok(3));
    for (n, &actual) in output.iter().enumerate() {
        let taps = &banks[usize::from(n >= boundary)];
        let mut expected = real(0.0);
        for (k, &tap) in taps.iter().enumerate().take(n + 1) {
            expected = expected + real(tap) * input[n - k];
        }
        assert_eq!(actual, expected, "sample {n}");
    }
}

#[test]
fn an_incompatible_replacement_leaves_the_old_bank_active() {
    let mut fir = Fir::new(&[1.0, 0.0]).unwrap();
    let mut output = [real(0.0)];
    assert_eq!(fir.process(&[real(1.0)], &mut output), Ok(1));
    let refused: [&[f32]; 5] = [
        &[],
        &[0.0],
        &[0.0, 1.0, 0.0],
        &[0.0, f32::NAN],
        &[f32::INFINITY, 1.0],
    ];
    for taps in refused {
        assert_eq!(
            fir.switch_taps(taps),
            Err(PhyError::InvalidParameter("taps"))
        );
    }
    assert_eq!(fir.process(&[real(2.0)], &mut output), Ok(1));
    assert_eq!(output, [real(2.0)]);
}

#[test]
fn a_drain_after_a_switch_uses_the_new_bank_once() {
    let mut fir = Fir::new(&[1.0, 0.0]).unwrap();
    let mut output = [real(0.0); 2];
    assert_eq!(fir.process(&[1.0, 2.0].map(real), &mut output), Ok(2));
    assert_eq!(fir.switch_taps(&[0.0, 1.0]), Ok(()));
    let mut tail = [real(99.0)];
    assert_eq!(fir.drain(&mut tail), Ok(1));
    assert_eq!(tail, [real(2.0)]);
    assert_eq!(fir.drain(&mut tail), Ok(0));
}

#[test]
fn a_switch_alone_does_not_create_a_tail() {
    let mut fir = Fir::new(&[1.0, 0.0]).unwrap();
    assert_eq!(fir.switch_taps(&[0.0, 1.0]), Ok(()));
    assert_eq!(fir.drain(&mut []), Ok(0));
}
