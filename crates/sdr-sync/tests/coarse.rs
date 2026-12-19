use std::f64::consts::TAU;

use sdr_dsp::Iq32;
use sdr_sync::coarse::{estimate_coarse_frequency, CoarseFrequencyError};

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

#[test]
fn recovers_signed_offsets_and_wraps_aliased_offsets() {
    let reference = [iq(1.0, 0.0), iq(0.0, 1.0), iq(-0.5, 0.0), iq(0.0, -0.5)];
    for (injected, expected) in [
        (0.03125, 0.03125),
        (-0.0625, -0.0625),
        (0.1249, 0.1249),
        (-0.1249, -0.1249),
        (0.1251, -0.1249),
        (-0.1251, 0.1249),
    ] {
        let received: Vec<_> = reference
            .iter()
            .cycle()
            .take(8)
            .enumerate()
            .map(|(index, sample)| {
                let (sin, cos) = (0.37 + TAU * injected * index as f64).sin_cos();
                let (re, im) = (f64::from(sample.re), f64::from(sample.im));
                iq(
                    (2.5 * (re * cos - im * sin)) as f32,
                    (2.5 * (re * sin + im * cos)) as f32,
                )
            })
            .collect();

        let (first, second) = received.split_at(4);
        let estimate = estimate_coarse_frequency(first, second, 0.1, 0.99).unwrap();
        assert!(
            (estimate - expected).abs() < 1e-8,
            "offset {injected}, estimate {estimate}"
        );
    }
}
