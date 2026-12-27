use sdr_dsp::{Decimator, DspBlock, Iq32};

/// Convolves every input (newest tap first, zero history), then keeps 0, D, 2D.
fn direct(input: &[Iq32], taps: &[f32], factor: usize) -> Vec<Iq32> {
    let full = (0..input.len()).map(|index| {
        let mut sum = Iq32::default();
        for (&tap, sample) in taps.iter().zip(input[..=index].iter().rev()) {
            sum.re += tap * sample.re;
            sum.im += tap * sample.im;
        }
        sum
    });
    full.step_by(factor).collect()
}

fn decimate(decimator: &mut Decimator, chunks: &[&[Iq32]]) -> Vec<Iq32> {
    let mut retained = Vec::new();
    for chunk in chunks {
        let mut output = vec![Iq32::default(); decimator.output_len(chunk.len())];
        assert_eq!(decimator.process(chunk, &mut output), Ok(output.len()));
        retained.extend(output);
    }
    retained
}

#[test]
fn keeps_phase_zero_and_tap_order_across_chunks() {
    let taps = [1.0, 2.0, 4.0];
    let input = [1.0, 2.0, 3.0, 4.0, 5.0].map(|re| Iq32 { re, im: 0.0 });
    // y2 = 3 + 2*2 + 4*1, y4 = 5 + 2*4 + 4*3.
    let expected = [1.0, 11.0, 25.0].map(|re| Iq32 { re, im: 0.0 });
    assert_eq!(direct(&input, &taps, 2), expected);
    let (head, tail) = input.split_at(1);
    for chunks in [&[&input[..]][..], &[head, tail][..]] {
        let mut decimator = Decimator::new(&taps, 2).unwrap();
        assert_eq!(decimator.output_len(input.len()), 3);
        assert_eq!(decimate(&mut decimator, chunks), expected);
    }
}
