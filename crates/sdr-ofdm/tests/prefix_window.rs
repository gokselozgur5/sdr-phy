use sdr_dsp::{Iq32, PhyError};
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

#[test]
fn advance_is_bounded_by_the_prefix() {
    let (framing, framed) = framed_tone();
    let sentinel = [iq(9.0, 9.0); 4];
    let mut out = sentinel;
    assert_eq!(
        framing.remove_early(3, &framed, &mut out),
        Err(PhyError::InvalidParameter("cyclic prefix advance"))
    );
    assert_eq!(out, sentinel);
    assert_eq!(framing.remove_early(2, &framed, &mut out), Ok(4));
    assert_eq!(out, [TONE[2], TONE[3], TONE[0], TONE[1]]);
    assert_eq!(framing.remove_early(0, &framed, &mut out), Ok(4));
    assert_eq!(out, TONE);
}

#[test]
fn each_symbol_is_read_from_its_own_block() {
    let framing = CyclicPrefix::new(4, 2).unwrap();
    let mut framed = [0; 12];
    let mut out = [0; 8];
    assert_eq!(
        framing.insert(&[1, 2, 3, 4, 5, 6, 7, 8], &mut framed),
        Ok(12)
    );
    assert_eq!(framing.remove_early(1, &framed, &mut out), Ok(8));
    assert_eq!(out, [4, 1, 2, 3, 8, 5, 6, 7]);
}

#[test]
fn length_errors_leave_output_unchanged() {
    let framing = CyclicPrefix::new(4, 2).unwrap();
    let mut short = [99; 3];
    assert_eq!(
        framing.remove_early(1, &[0; 5], &mut short),
        Err(PhyError::InvalidParameter("incomplete block"))
    );
    assert_eq!(
        framing.remove_early(1, &[0; 6], &mut short),
        Err(PhyError::BufferTooSmall {
            required: 4,
            provided: 3
        })
    );
    assert_eq!(short, [99; 3]);
}
