#![forbid(unsafe_code)]

use std::f64::consts::TAU;

use sdr_dsp::Iq32;

fn components(sample: Iq32) -> (f64, f64) {
    (f64::from(sample.re), f64::from(sample.im))
}

// An all-positive BPSK preamble repeats every lag. Eight symbols keep the
// correlation angle unambiguous for offsets strictly below 1/16 cycle/symbol.
fn coarse_frequency(preamble: &[Iq32]) -> f64 {
    const LAG: usize = 8;
    let (real, imag) = preamble.iter().zip(preamble.iter().skip(LAG)).fold(
        (0.0, 0.0),
        |(real, imag), (&early, &late)| {
            let (a, b) = components(early);
            let (c, d) = components(late);
            (real + a * c + b * d, imag + a * d - b * c)
        },
    );
    imag.atan2(real) / LAG as f64
}

#[test]
fn coarse_frequency_resolves_both_signs_near_alias_boundary() {
    for cycles in [-0.062, 0.0, 0.062] {
        let expected = cycles * TAU;
        let preamble: [Iq32; 96] = std::array::from_fn(|index| {
            let (sin, cos) = (0.37 + expected * index as f64).sin_cos();
            Iq32 {
                re: cos as f32,
                im: sin as f32,
            }
        });
        let actual = coarse_frequency(&preamble);
        assert!(
            (actual - expected).abs() < 1e-8,
            "CFO {cycles:+} cycles/symbol: expected {expected}, measured {actual} rad/symbol"
        );
    }
}

// The output/input rotation exposes the correction applied to this symbol.
// Its angle cancels the instantaneous input phase, including noise and data.
fn residual(input: Iq32, output: Iq32, reference_phase: f64) -> (f64, bool) {
    let (a, b) = components(input);
    let (c, d) = components(output);
    let phase = reference_phase + (a * d - b * c).atan2(a * c + b * d);
    let (sin, cos) = (2.0 * phase).sin_cos();
    (0.5 * sin.atan2(cos), phase.cos().is_sign_negative())
}

#[test]
fn residual_preserves_bpsk_ambiguity_for_slip_detection() {
    use std::f64::consts::PI;

    let input = Iq32 { re: -0.8, im: 0.2 };
    for offset in [0.0, PI, TAU] {
        let (error, inverted) = residual(input, input, offset - 0.03);
        assert!((error + 0.03).abs() < 1e-12, "phase offset {offset}");
        assert_eq!(inverted, offset == PI, "phase offset {offset}");
    }
}
