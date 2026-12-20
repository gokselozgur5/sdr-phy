use sdr_dsp::{DspBlock, Fir, Iq32};

fn sample(index: usize) -> Iq32 {
    Iq32 {
        re: (index % 9) as f32 / 8.0 - 0.5,
        im: (index % 7) as f32 / 6.0 - 0.5,
    }
}

fn scalar_fir(taps: &[f32], input: &[Iq32]) -> Vec<Iq32> {
    let mut history = vec![Iq32::default(); taps.len()];
    let mut newest = 0;
    input
        .iter()
        .map(|&value| {
            newest = (newest + history.len() - 1) % history.len();
            history[newest] = value;
            let (older, newer) = history.split_at(newest);
            let mut sum = Iq32::default();
            for (&tap, delayed) in taps.iter().zip(newer.iter().chain(older)) {
                sum.re += tap * delayed.re;
                sum.im += tap * delayed.im;
            }
            sum
        })
        .collect()
}

fn close(actual: Iq32, expected: Iq32) {
    let tol = 1.0e-5;
    assert!((actual.re - expected.re).abs() <= tol);
    assert!((actual.im - expected.im).abs() <= tol);
}

#[test]
fn odd_length_filters_match_the_scalar_reference() {
    for tap_len in [1usize, 3, 5, 7] {
        let taps: Vec<f32> = (0..tap_len).map(|i| 0.5 - i as f32 * 0.125).collect();
        let input: Vec<_> = (0..17).map(sample).collect();
        let expected = scalar_fir(&taps, &input);
        let mut fir = Fir::new(&taps).unwrap();
        let mut actual = vec![Iq32::default(); input.len()];
        assert_eq!(fir.process(&input, &mut actual), Ok(input.len()));
        for (got, want) in actual.iter().zip(&expected) {
            close(*got, *want);
        }
    }
}
