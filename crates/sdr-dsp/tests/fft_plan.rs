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
