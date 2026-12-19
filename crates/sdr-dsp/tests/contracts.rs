use sdr_dsp::{Iq32, PhyError};
use std::mem::{align_of, offset_of, size_of};

#[test]
fn iq32_layout_matches_streaming_contract() {
    assert_eq!(size_of::<Iq32>(), 8);
    assert_eq!(align_of::<Iq32>(), 4);
    assert_eq!(offset_of!(Iq32, re), 0);
    assert_eq!(offset_of!(Iq32, im), 4);
}

#[test]
fn iq32_defaults_to_zero() {
    assert_eq!(Iq32::default(), Iq32 { re: 0.0, im: 0.0 });
}

#[test]
fn buffer_too_small_preserves_sample_counts() {
    let error: PhyError = PhyError::BufferTooSmall {
        required: 5,
        provided: 3,
    };
    let PhyError::BufferTooSmall { required, provided } = error else {
        panic!("expected BufferTooSmall");
    };
    assert_eq!((required, provided), (5, 3));
}
