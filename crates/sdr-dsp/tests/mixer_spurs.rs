use sdr_dsp::{DspBlock, Iq32, NcoMixer};
use std::f64::consts::TAU;

const LENGTH: usize = 1024;
const BIN: usize = 37;

// Evaluate the DFT directly so the measurement does not rely on the DSP FFT.
fn spectrum(samples: &[Iq32; LENGTH]) -> Vec<f64> {
    (0..samples.len())
        .map(|bin| {
            let (mut re, mut im) = (0.0, 0.0);
            for (index, sample) in samples.iter().enumerate() {
                let (sin, cos) = (-TAU * (bin * index) as f64 / LENGTH as f64).sin_cos();
                let (x, y) = (f64::from(sample.re), f64::from(sample.im));
                re += x * cos - y * sin;
                im += x * sin + y * cos;
            }
            re.hypot(im) / LENGTH as f64
        })
        .collect()
}

#[test]
fn finds_coherent_carrier_and_detects_periodic_phase_jumps() {
    let mut mixer = NcoMixer::new(LENGTH as f64, BIN as f64).unwrap();
    let mut trace = [Iq32::default(); LENGTH];
    let input = [Iq32 { re: 1.0, im: 0.0 }; 128];
    for block in trace.chunks_exact_mut(input.len()) {
        assert_eq!(mixer.process(&input, block), Ok(input.len()));
    }
    let coherent = spectrum(&trace);
    assert!((coherent[BIN] - 1.0).abs() < 1e-6);
    let largest_spur = coherent[..BIN]
        .iter()
        .chain(&coherent[BIN + 1..])
        .copied()
        .fold(0.0, f64::max);
    assert!(largest_spur < 1e-6, "largest spur: {largest_spur}");
    // A half-turn every block cancels the carrier and creates sidebands four bins to either side.
    for block in trace.chunks_exact_mut(input.len()).skip(1).step_by(2) {
        for sample in block {
            sample.re = -sample.re;
            sample.im = -sample.im;
        }
    }
    let discontinuous = spectrum(&trace);
    assert!(discontinuous[BIN] < 1e-6);
    assert!(discontinuous[BIN - 4] > 0.63);
    assert!(discontinuous[BIN + 4] > 0.63);
}
