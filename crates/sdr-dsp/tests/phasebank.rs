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

/// Integer-valued samples and taps keep every f32 sum exact.
fn workload() -> ([f32; 16], [Iq32; 64]) {
    let taps = std::array::from_fn(|index| (index % 7) as f32 - 3.0);
    let input = std::array::from_fn(|index| Iq32 {
        re: (index * 3 % 17) as f32 - 8.0,
        im: (index * 7 % 19) as f32 - 9.0,
    });
    (taps, input)
}

/// Models the multiply counts; the decimator exposes no counter.
#[test]
fn matches_direct_filtering_with_fewer_modeled_multiplies() {
    let (taps, input) = workload();
    for (factor, expected) in [(2, 512), (4, 256), (8, 128)] {
        let mut decimator = Decimator::new(&taps, factor).unwrap();
        let outputs = decimate(&mut decimator, &[&input]);
        assert_eq!(outputs, direct(&input, &taps, factor));
        let full = taps.len() * input.len();
        let polyphase = taps.len() * outputs.len();
        assert_eq!((full, polyphase), (1024, expected));
        println!("factor {factor}: modeled multiplies direct {full}, polyphase {polyphase}");
    }
}
