//! Normalized complex correlation of a known preamble window.

use sdr_dsp::Iq32;

fn finish(real: f64, imag: f64, energy: f64, reference_energy: f64) -> f64 {
    let usable = |value: f64| value.is_finite() && value > 0.0;
    if !usable(reference_energy) || !usable(energy) {
        return 0.0;
    }
    let ratio = real.hypot(imag) / (reference_energy * energy).sqrt();
    if !ratio.is_finite() {
        return 0.0;
    }
    ratio.min(1.0)
}

fn accumulate(reference: Iq32, sample: Iq32, real: &mut f64, imag: &mut f64, energy: &mut f64) {
    let (a, b) = (f64::from(reference.re), f64::from(reference.im));
    let (x, y) = (f64::from(sample.re), f64::from(sample.im));
    *real += a * x + b * y;
    *imag += a * y - b * x;
    *energy += x * x + y * y;
}

/// Scores one aligned window with sequential scalar accumulation.
///
/// Returns 0.0 if the slices differ in length, if `reference_energy` or the
/// sample energy is not finite and positive, or if the ratio is not finite.
pub fn score_scalar(reference: &[Iq32], samples: &[Iq32], reference_energy: f64) -> f64 {
    if reference.len() != samples.len() {
        return 0.0;
    }
    let (mut real, mut imag, mut energy) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (&tap, &sample) in reference.iter().zip(samples) {
        accumulate(tap, sample, &mut real, &mut imag, &mut energy);
    }
    finish(real, imag, energy, reference_energy)
}

/// Portable lane count used by the vector correlator.
pub const WIDTH: usize = 4;

/// Scores one window with a portable vector path and a scalar tail.
///
/// Returns 0.0 if the slices differ in length, if `reference_energy` or the
/// sample energy is not finite and positive, or if the ratio is not finite.
pub fn score(reference: &[Iq32], samples: &[Iq32], reference_energy: f64) -> f64 {
    if reference.len() != samples.len() {
        return 0.0;
    }
    let (taps, tap_tail) = reference.as_chunks::<WIDTH>();
    let (windows, window_tail) = samples.as_chunks::<WIDTH>();
    let (mut real, mut imag, mut energy) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (tap_chunk, sample_chunk) in taps.iter().zip(windows) {
        let mut lane_real = [0.0_f64; WIDTH];
        let mut lane_imag = [0.0_f64; WIDTH];
        let mut lane_energy = [0.0_f64; WIDTH];
        for lane in 0..WIDTH {
            accumulate(
                tap_chunk[lane],
                sample_chunk[lane],
                &mut lane_real[lane],
                &mut lane_imag[lane],
                &mut lane_energy[lane],
            );
        }
        for lane in 0..WIDTH {
            real += lane_real[lane];
            imag += lane_imag[lane];
            energy += lane_energy[lane];
        }
    }
    for (&tap, &sample) in tap_tail.iter().zip(window_tail) {
        accumulate(tap, sample, &mut real, &mut imag, &mut energy);
    }
    finish(real, imag, energy, reference_energy)
}
