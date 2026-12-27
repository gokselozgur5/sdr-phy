//! Heap use of chirp demodulation.

#![forbid(unsafe_code)]

use allocation_counter::measure;
use sdr_dsp::Iq32;
use sdr_mod::{Chirp, ChirpDemodulator};

#[test]
fn demodulation_uses_no_heap() {
    let chirp = Chirp::new(7, 125_000.0).unwrap();
    let mut window = [Iq32::default(); 128];
    chirp.modulate(&[90], &mut window).unwrap();
    let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
    let mut scratch = [Iq32::default(); 256];
    let mut output = [0; 1];
    let _ = measure(|| {});
    for _ in 0..2 {
        let burst = measure(|| {
            demodulator
                .demodulate(&window, &mut scratch, &mut output)
                .unwrap();
        });
        let peak = measure(|| {
            demodulator.demodulate_peak(&window, &mut scratch).unwrap();
        });
        assert_eq!((burst.count_total, peak.count_total), (0, 0));
        assert_eq!(output, [90]);
    }
}
