//! Reuse of one fixed-length forward and inverse plan.

#![forbid(unsafe_code)]

use allocation_counter::measure;
use sdr_dsp::{DspBlock, Fft, Iq32, PhyError};
use std::hint::black_box;

const LEN: usize = 8;

fn samples() -> [Iq32; LEN] {
    std::array::from_fn(|index| Iq32 {
        re: index as f32 / 8.0 - 0.5,
        im: 0.25 - (index % 3) as f32 / 4.0,
    })
}

#[test]
fn repeated_round_trips_recover_the_input() -> Result<(), PhyError> {
    let mut forward = Fft::new(LEN)?;
    let mut inverse = Fft::inverse(LEN)?;
    let original = samples();
    let mut buffer = original;
    let mut bins = [Iq32::default(); LEN];
    for round in 0..100 {
        assert_eq!(forward.process(&buffer, &mut bins), Ok(LEN));
        assert_eq!(inverse.process(&bins, &mut buffer), Ok(LEN));
        for (got, want) in buffer.iter().zip(&original) {
            assert!((got.re - want.re).abs() <= 1e-5, "round {round}: {got:?}");
            assert!((got.im - want.im).abs() <= 1e-5, "round {round}: {got:?}");
        }
    }
    Ok(())
}

fn bits(samples: &[Iq32]) -> Vec<(u32, u32)> {
    samples
        .iter()
        .map(|sample| (sample.re.to_bits(), sample.im.to_bits()))
        .collect()
}

#[test]
fn short_input_leaves_both_buffers_untouched() -> Result<(), PhyError> {
    for mut plan in [Fft::new(LEN)?, Fft::inverse(LEN)?] {
        let input = samples();
        let mut output = samples();
        output.reverse();
        let (input_before, output_before) = (bits(&input), bits(&output));
        assert_eq!(
            plan.process(&input[..4], &mut output),
            Err(PhyError::InvalidParameter("length"))
        );
        assert_eq!(bits(&input), input_before);
        assert_eq!(bits(&output), output_before);
    }
    Ok(())
}

#[test]
fn planned_transforms_use_no_heap() -> Result<(), PhyError> {
    let mut forward = Fft::new(LEN)?;
    let mut inverse = Fft::inverse(LEN)?;
    let input = samples();
    let mut output = [Iq32::default(); LEN];
    let _ = measure(|| {});
    let mut result = Ok(0);
    let stats = measure(|| {
        for round in 0..100 {
            let plan = if round % 2 == 0 {
                &mut forward
            } else {
                &mut inverse
            };
            result = result.and(plan.process(black_box(&input), &mut output));
            black_box(&output);
        }
    });
    result?;
    assert_eq!(stats.count_total, 0, "{stats:?}");
    Ok(())
}

fn seeded_input(len: usize) -> Vec<Iq32> {
    let mut state = 0x2545_f491_u32;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (f64::from(state) / f64::from(u32::MAX) - 0.5) as f32
    };
    (0..len)
        .map(|_| Iq32 {
            re: next(),
            im: next(),
        })
        .collect()
}

fn direct_transform(input: &[Iq32]) -> Vec<(f64, f64)> {
    let len = input.len();
    let twiddles: Vec<(f64, f64)> = (0..len)
        .map(|power| (-std::f64::consts::TAU * power as f64 / len as f64).sin_cos())
        .collect();
    (0..len)
        .map(|k| {
            input.iter().enumerate().fold((0.0, 0.0), |sum, (n, x)| {
                let (sin, cos) = twiddles[k * n % len];
                let (re, im) = (f64::from(x.re), f64::from(x.im));
                (sum.0 + re * cos - im * sin, sum.1 + re * sin + im * cos)
            })
        })
        .collect()
}

#[test]
fn matches_direct_transform_up_to_4096() -> Result<(), PhyError> {
    for len in [1024, 2048, 4096] {
        let input = seeded_input(len);
        let mut output = vec![Iq32::default(); len];
        assert_eq!(Fft::new(len)?.process(&input, &mut output), Ok(len));
        let want = direct_transform(&input);
        let peak = want.iter().fold(0.0_f64, |p, w| p.max(w.0.hypot(w.1)));
        for (bin, (got, want)) in output.iter().zip(want).enumerate() {
            let (re, im) = (f64::from(got.re) - want.0, f64::from(got.im) - want.1);
            let error = re.hypot(im) / peak;
            assert!(error < 1e-5, "length {len}, bin {bin}: {error}");
        }
    }
    Ok(())
}

#[test]
fn inverse_matches_direct_transform_up_to_4096() -> Result<(), PhyError> {
    for len in [1024, 2048, 4096] {
        let input = seeded_input(len);
        let mut output = vec![Iq32::default(); len];
        assert_eq!(Fft::inverse(len)?.process(&input, &mut output), Ok(len));
        let conjugated: Vec<Iq32> = input.iter().map(|x| Iq32 { im: -x.im, ..*x }).collect();
        let scale = len as f64;
        let want: Vec<(f64, f64)> = direct_transform(&conjugated)
            .into_iter()
            .map(|(re, im)| (re / scale, -im / scale))
            .collect();
        let peak = want.iter().fold(0.0_f64, |p, w| p.max(w.0.hypot(w.1)));
        for (bin, (got, want)) in output.iter().zip(want).enumerate() {
            let (re, im) = (f64::from(got.re) - want.0, f64::from(got.im) - want.1);
            let error = re.hypot(im) / peak;
            assert!(error < 1e-5, "length {len}, bin {bin}: {error}");
        }
    }
    Ok(())
}

#[test]
fn planned_transform_uses_no_heap_at_4096() -> Result<(), PhyError> {
    let mut plan = Fft::new(4096)?;
    let input = seeded_input(4096);
    let mut output = vec![Iq32::default(); 4096];
    let _ = measure(|| {});
    let mut result = Ok(0);
    let stats = measure(|| {
        result = plan.process(black_box(&input), &mut output);
        black_box(&output);
    });
    assert_eq!(result, Ok(4096));
    assert_eq!(stats.count_total, 0, "{stats:?}");
    Ok(())
}
