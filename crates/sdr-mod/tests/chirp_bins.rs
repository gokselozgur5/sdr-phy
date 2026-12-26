use core::f64::consts::TAU;
use sdr_dsp::{Iq32, PhyError};
use sdr_mod::{Chirp, ChirpPeak};

const CHIPS: usize = 128;

/// SF 7 window whose dechirped tone sits at `position` bins, from the chirp phase law.
fn tone(position: f64) -> Vec<Iq32> {
    let chips = CHIPS as f64;
    (0..CHIPS)
        .map(|n| {
            let n = n as f64;
            let turns = n * n / (2.0 * chips) - n / 2.0 + position * n / chips;
            let (sin, cos) = (turns * TAU).sin_cos();
            Iq32 {
                re: cos as f32,
                im: sin as f32,
            }
        })
        .collect()
}

fn report(window: &[Iq32]) -> ChirpPeak {
    let chirp = Chirp::new(7, 125_000.0).unwrap();
    let mut scratch = [Iq32::default(); 2 * CHIPS];
    chirp.demodulate_peak(window, &mut scratch).unwrap()
}

#[test]
fn exactly_tied_bins_are_ambiguous() {
    let window: Vec<Iq32> = tone(3.0)
        .into_iter()
        .zip(tone(9.0))
        .map(|(a, b)| a + b)
        .collect();
    let peak = report(&window);
    assert!(peak.ambiguous);
    assert!(peak.bin == 3 || peak.bin == 9);
    assert!((peak.confidence - 0.5).abs() < 1e-4);
}
