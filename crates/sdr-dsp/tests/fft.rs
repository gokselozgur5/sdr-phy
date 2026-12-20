use sdr_dsp::{DspBlock, Fft, Iq32, PhyError};
use std::f64::consts::TAU;

fn dft(input: &[Iq32]) -> Vec<Iq32> {
    let n = input.len();
    (0..n)
        .map(|bin| {
            let mut re = 0.0;
            let mut im = 0.0;
            for (index, sample) in input.iter().enumerate() {
                let angle = -TAU * (bin * index) as f64 / n as f64;
                let (sin, cos) = angle.sin_cos();
                re += f64::from(sample.re) * cos - f64::from(sample.im) * sin;
                im += f64::from(sample.re) * sin + f64::from(sample.im) * cos;
            }
            Iq32 {
                re: re as f32,
                im: im as f32,
            }
        })
        .collect()
}

fn assert_close(actual: &[Iq32], expected: &[Iq32]) {
    assert_eq!(actual.len(), expected.len());
    for (got, want) in actual.iter().zip(expected) {
        assert!((got.re - want.re).abs() <= 3e-5, "{got:?} vs {want:?}");
        assert!((got.im - want.im).abs() <= 3e-5, "{got:?} vs {want:?}");
    }
}

fn transform(len: usize, input: &[Iq32]) -> Vec<Iq32> {
    let mut fft = Fft::new(len).unwrap();
    let mut output = vec![Iq32::default(); len];
    assert_eq!(fft.process(input, &mut output), Ok(len));
    output
}

#[test]
fn impulses_match_direct_dft() {
    let len = 16;
    let mut impulse = vec![Iq32::default(); len];
    impulse[0] = Iq32 { re: 1.0, im: 0.0 };
    assert_close(&transform(len, &impulse), &dft(&impulse));
}

#[test]
fn tones_and_seeded_inputs_match_direct_dft() {
    let len = 16;
    let tone: Vec<_> = (0..len)
        .map(|index| {
            let angle = TAU * 3.0 * index as f64 / len as f64;
            Iq32 {
                re: angle.cos() as f32,
                im: angle.sin() as f32,
            }
        })
        .collect();
    assert_close(&transform(len, &tone), &dft(&tone));

    let mut state = 0x5344_525F_5048_5931_u64;
    let seeded: Vec<_> = (0..len)
        .map(|_| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let re = ((state >> 40) as f32 / 16_777_216.0) * 2.0 - 1.0;
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let im = ((state >> 40) as f32 / 16_777_216.0) * 2.0 - 1.0;
            Iq32 { re, im }
        })
        .collect();
    assert_close(&transform(len, &seeded), &dft(&seeded));
}

#[test]
fn inverse_transform_normalizes_and_recovers_the_input() {
    let len = 16;
    let mut impulse = vec![Iq32::default(); len];
    impulse[0] = Iq32 { re: 1.0, im: 0.0 };
    let mut inverse = Fft::inverse(len).unwrap();
    let mut bins = vec![Iq32::default(); len];
    assert_eq!(inverse.process(&impulse, &mut bins), Ok(len));
    let expected = Iq32 {
        re: 1.0 / len as f32,
        im: 0.0,
    };
    assert_close(&bins, &vec![expected; len]);

    let spectrum = transform(len, &impulse);
    let mut recovered = vec![Iq32::default(); len];
    assert_eq!(inverse.process(&spectrum, &mut recovered), Ok(len));
    assert_close(&recovered, &impulse);
}

#[test]
fn invalid_lengths_leave_samples_unrearranged() {
    for len in [0, 3, 6, 7, 12] {
        assert_eq!(
            Fft::new(len).err(),
            Some(PhyError::InvalidParameter("length"))
        );
        assert_eq!(
            Fft::inverse(len).err(),
            Some(PhyError::InvalidParameter("length"))
        );
    }

    let sentinel = Iq32 { re: 9.0, im: -4.0 };
    let input = [sentinel; 8];
    let mut output = [sentinel; 8];
    let mut fft = Fft::new(8).unwrap();
    assert_eq!(
        fft.process(&input[..6], &mut output),
        Err(PhyError::InvalidParameter("length"))
    );
    assert_eq!(output, [sentinel; 8]);
}

#[test]
fn short_output_preserves_destination_and_later_transform() {
    let mut impulse = [Iq32::default(); 8];
    impulse[0] = Iq32 { re: 1.0, im: 0.0 };
    let sentinel = Iq32 { re: 9.0, im: -4.0 };
    let mut fft = Fft::new(8).unwrap();
    let mut short = [sentinel; 3];
    assert_eq!(
        fft.process(&impulse, &mut short),
        Err(PhyError::BufferTooSmall {
            required: 8,
            provided: 3,
        })
    );
    assert_eq!(short, [sentinel; 3]);
    assert_close(&transform(8, &impulse), &dft(&impulse));
    let mut output = [Iq32::default(); 8];
    assert_eq!(fft.process(&impulse, &mut output), Ok(8));
    assert_close(&output, &dft(&impulse));
}
