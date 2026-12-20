//! Normalized complex correlation of a known preamble window.

use sdr_dsp::Iq32;

fn finish(real: f64, imag: f64, energy: f64, reference_energy: f64) -> f64 {
    if energy == 0.0 {
        return 0.0;
    }
    (real.hypot(imag) / (reference_energy * energy).sqrt()).min(1.0)
}

fn accumulate(reference: Iq32, sample: Iq32, real: &mut f64, imag: &mut f64, energy: &mut f64) {
    let (a, b) = (f64::from(reference.re), f64::from(reference.im));
    let (x, y) = (f64::from(sample.re), f64::from(sample.im));
    *real += a * x + b * y;
    *imag += a * y - b * x;
    *energy += x * x + y * y;
}

/// Scores one aligned window with sequential scalar accumulation.
pub fn score_scalar(reference: &[Iq32], samples: &[Iq32], reference_energy: f64) -> f64 {
    let (mut real, mut imag, mut energy) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (&tap, &sample) in reference.iter().zip(samples) {
        accumulate(tap, sample, &mut real, &mut imag, &mut energy);
    }
    finish(real, imag, energy, reference_energy)
}
