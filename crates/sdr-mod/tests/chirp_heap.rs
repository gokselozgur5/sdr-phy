//! Heap use of chirp demodulation.

#![forbid(unsafe_code)]

use allocation_counter::measure;
use sdr_dsp::Iq32;
use sdr_mod::Chirp;

#[test]
fn demodulation_uses_no_heap() {
    let chirp = Chirp::new(7, 125_000.0).unwrap();
    let mut samples = [Iq32::default(); 256];
    chirp.modulate(&[3, 90], &mut samples).unwrap();
    let mut scratch = [Iq32::default(); 256];
    let mut output = [0; 2];
    let _ = measure(|| {});
    let burst = measure(|| {
        chirp
            .demodulate(&samples, &mut scratch, &mut output)
            .unwrap();
    });
    let peak = measure(|| {
        for window in samples.as_chunks::<128>().0 {
            chirp.demodulate_peak(window, &mut scratch).unwrap();
        }
    });
    assert_eq!((burst.count_total, peak.count_total), (0, 0));
}
