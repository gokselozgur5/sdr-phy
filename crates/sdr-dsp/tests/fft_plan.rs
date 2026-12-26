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
