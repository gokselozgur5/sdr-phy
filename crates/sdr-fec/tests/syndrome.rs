use sdr_dsp::PhyError;
use sdr_fec::{encode_rs, rs_error_locator, rs_error_positions, rs_syndromes, RS_K, RS_N};

fn codeword() -> [u8; RS_N] {
    let info: [u8; RS_K] = core::array::from_fn(|i| i as u8);
    let mut word = [0; RS_N];
    encode_rs(&info, &mut word).unwrap();
    word
}

fn corrupted(errors: &[(usize, u8)]) -> [u8; RS_N] {
    let mut word = codeword();
    for &(index, value) in errors {
        word[index] ^= value;
    }
    word
}

#[test]
fn syndromes_use_the_ccsds_root_sequence() {
    assert_eq!(rs_syndromes(&codeword()), Ok([0; 32]));
    let word = corrupted(&[(0, 0x01), (200, 0x80)]);
    let syndromes = rs_syndromes(&word).unwrap();
    assert_eq!(syndromes[..4], [0x81, 0xCB, 0x72, 0xB6]);
}

#[test]
fn locator_is_the_product_over_error_roots() {
    let mut locator = [0xA5; 4];
    assert_eq!(rs_error_locator(&codeword(), &mut locator), Ok(0));
    assert_eq!(locator, [0x01, 0xA5, 0xA5, 0xA5]);
    let word = corrupted(&[(0, 0x01), (200, 0x80)]);
    assert_eq!(rs_error_locator(&word, &mut locator), Ok(2));
    assert_eq!(locator, [0x01, 0x6B, 0x9E, 0xA5]);
}

#[test]
fn positions_are_byte_indices_at_both_ends() {
    let mut positions = [usize::MAX; 3];
    assert_eq!(rs_error_positions(&codeword(), &mut positions), Ok(0));
    assert_eq!(positions, [usize::MAX; 3]);
    for pair in [[0, 200], [0, 254]] {
        let word = corrupted(&[(pair[0], 0x01), (pair[1], 0x80)]);
        assert_eq!(rs_error_positions(&word, &mut positions), Ok(2));
        assert_eq!(positions, [pair[0], pair[1], usize::MAX]);
    }
}

#[test]
fn too_many_errors_are_rejected() {
    let errors: [(usize, u8); 17] = core::array::from_fn(|i| (i, 0x01));
    let word = corrupted(&errors);
    let expected = Err(PhyError::InvalidParameter("error locator"));
    let (mut locator, mut positions) = ([0xA5; 33], [usize::MAX; 32]);
    assert_eq!(rs_error_locator(&word, &mut locator), expected);
    assert_eq!(rs_error_positions(&word, &mut positions), expected);
    assert_eq!((locator, positions), ([0xA5; 33], [usize::MAX; 32]));
}

#[test]
fn bad_lengths_leave_buffers_untouched() {
    let word = corrupted(&[(0, 0x01), (200, 0x80)]);
    let (mut locator, mut positions) = ([0xA5; 2], [usize::MAX; 1]);
    let short = |required, provided| Err(PhyError::BufferTooSmall { required, provided });
    assert_eq!(rs_error_locator(&word, &mut locator), short(3, 2));
    assert_eq!(rs_error_positions(&word, &mut positions), short(2, 1));
    assert_eq!((locator, positions), ([0xA5; 2], [usize::MAX; 1]));
    assert_eq!(
        rs_syndromes(&word[1..]),
        Err(PhyError::InvalidParameter("codeword length"))
    );
}
