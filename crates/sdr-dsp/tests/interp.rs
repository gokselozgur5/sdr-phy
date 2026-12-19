use sdr_dsp::{DspBlock, Interpolator, Iq32};

#[test]
fn every_phase_matches_direct_fir_for_split_impulse() {
    let taps = [2.0, -3.0, 5.0, 7.0, -11.0, 13.0, 17.0];
    let impulse = Iq32 { re: 1.0, im: -2.0 };
    let input = [impulse, Iq32::default(), Iq32::default(), Iq32::default()];

    for factor in [1, 3, 8] {
        let mut inserted = vec![Iq32::default(); input.len() * factor];
        for (slot, sample) in inserted.iter_mut().step_by(factor).zip(input) {
            *slot = sample;
        }
        let expected: Vec<_> = (0..inserted.len())
            .map(|n| {
                let mut sum = Iq32::default();
                for (&tap, sample) in taps.iter().zip(inserted[..=n].iter().rev()) {
                    sum.re += tap * sample.re;
                    sum.im += tap * sample.im;
                }
                sum
            })
            .collect();

        let mut interpolator = Interpolator::new(&taps, factor).unwrap();
        let mut actual = vec![Iq32::default(); expected.len()];
        let (first, rest) = actual.split_at_mut(factor);
        assert_eq!(interpolator.process(&input[..1], first), Ok(factor));
        assert_eq!(interpolator.process(&input[1..], rest), Ok(3 * factor));
        assert_eq!(actual, expected, "factor {factor}");
    }
}
