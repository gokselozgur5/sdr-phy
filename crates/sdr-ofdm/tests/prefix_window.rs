use sdr_dsp::Iq32;
use sdr_ofdm::CyclicPrefix;

const fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

/// Bin-1 tone of a 4-point symbol and its cyclic prefix framing with 2 samples.
const TONE: [Iq32; 4] = [iq(1.0, 0.0), iq(0.0, 1.0), iq(-1.0, 0.0), iq(0.0, -1.0)];

fn framed_tone() -> (CyclicPrefix, [Iq32; 6]) {
    let framing = CyclicPrefix::new(4, 2).unwrap();
    let mut framed = [Iq32::default(); 6];
    assert_eq!(framing.insert(&TONE, &mut framed), Ok(6));
    (framing, framed)
}

#[test]
fn early_window_rotates_bin_one_by_the_predicted_ramp() {
    let (framing, framed) = framed_tone();
    let mut out = [Iq32::default(); 4];
    assert_eq!(framing.remove_early(1, &framed, &mut out), Ok(4));
    // exp(-j*2*pi*1*1/4) = -j
    assert_eq!(out, TONE.map(|sample| sample * iq(0.0, -1.0)));
}
