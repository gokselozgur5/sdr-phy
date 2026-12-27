use core::f64::consts::TAU;
use sdr_dsp::{Iq32, PhyError};
use sdr_mod::{Chirp, ChirpDemodulator, ChirpPeak};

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
    let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
    let mut scratch = [Iq32::default(); 2 * CHIPS];
    demodulator.demodulate_peak(window, &mut scratch).unwrap()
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

/// Signed distance from `expected` to the reported position on the circle of bins.
fn error(peak: ChirpPeak, expected: f64) -> f64 {
    let chips = CHIPS as f64;
    let position = f64::from(peak.bin) + f64::from(peak.displacement);
    (position - expected + chips / 2.0).rem_euclid(chips) - chips / 2.0
}

#[test]
fn clean_symbols_sit_on_their_bin() {
    for symbol in [0u16, 1, 64, 127] {
        let peak = report(&tone(f64::from(symbol)));
        assert_eq!((peak.bin, peak.ambiguous), (symbol, false));
        assert!(peak.displacement.abs() < 1e-3, "{peak:?}");
        assert!((peak.confidence - 1.0).abs() < 1e-4);
    }
}

#[test]
fn displacement_wraps_around_bin_zero() {
    for (position, bin) in [(127.75, 0), (0.25, 0), (127.25, 127), (126.6, 127)] {
        let peak = report(&tone(position));
        assert_eq!((peak.bin, peak.ambiguous), (bin, false));
        assert!(error(peak, position).abs() < 1e-3, "{position}: {peak:?}");
    }
}

#[test]
fn rejects_bad_windows_and_short_scratch() {
    let chirp = Chirp::new(7, 125_000.0).unwrap();
    let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
    let mut scratch = [Iq32::default(); 2 * CHIPS];
    let window = tone(0.0);
    assert_eq!(
        demodulator.demodulate_peak(&window[1..], &mut scratch),
        Err(PhyError::InvalidParameter("sample count"))
    );
    assert_eq!(
        demodulator.demodulate_peak(&window, &mut scratch[1..]),
        Err(PhyError::BufferTooSmall {
            required: 2 * CHIPS,
            provided: 2 * CHIPS - 1,
        })
    );
    assert_eq!(
        demodulator.demodulate_peak(&[Iq32::default(); CHIPS], &mut scratch),
        Err(PhyError::InvalidParameter("silent window"))
    );
}
