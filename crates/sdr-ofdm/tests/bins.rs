use sdr_dsp::PhyError;
use sdr_ofdm::ResourceMap;

// Guards sit at bins 3, 4, 5 and DC at bin 0, so neither list names them.
const DATA: [usize; 3] = [1, 6, 7];
const PILOTS: [usize; 1] = [2];

#[test]
fn rejects_overlapping_and_out_of_range_bins() {
    let bad = Err(PhyError::InvalidParameter("subcarrier map"));
    assert_eq!(ResourceMap::new(8, &[1, 2, 6, 7], &PILOTS), bad);
    assert_eq!(ResourceMap::new(8, &[1, 6, 1], &PILOTS), bad);
    assert_eq!(ResourceMap::new(8, &DATA, &[2, 2]), bad);
    assert_eq!(ResourceMap::new(8, &[1, 8], &PILOTS), bad);
    assert_eq!(ResourceMap::new(8, &DATA, &[8]), bad);
    assert_eq!(ResourceMap::new(8, &[], &PILOTS), bad);
    assert!(ResourceMap::new(8, &DATA, &[]).is_ok());
}

#[test]
fn unusable_length_is_rejected() {
    let bad = Err(PhyError::InvalidParameter("length"));
    assert_eq!(ResourceMap::new(usize::MAX, &[1], &[2]), bad);
    assert_eq!(ResourceMap::new(12, &[1], &[2]), bad);
    let too_big = 1 << (usize::BITS - 1);
    assert_eq!(ResourceMap::new(too_big, &[1], &[2]), bad);
}

#[test]
fn round_trips_and_clears_unused_bins() {
    let map = ResourceMap::new(8, &DATA, &PILOTS).unwrap();
    let mut bins = [99; 9];
    assert_eq!(map.map(&[10, 20, 30], &[5], &mut bins), Ok(8));
    assert_eq!(bins, [0, 10, 5, 0, 0, 0, 20, 30, 99]);

    let (mut data, mut pilots) = ([0; 3], [0; 1]);
    assert_eq!(map.demap(&bins[..8], &mut data, &mut pilots), Ok(1));
    assert_eq!((data, pilots), ([10, 20, 30], [5]));
}

#[test]
fn keeps_symbol_and_list_order() {
    let map = ResourceMap::new(4, &[3, 1], &[2]).unwrap();
    let mut bins = [9; 8];
    assert_eq!(map.map(&[1, 2, 3, 4], &[5, 6], &mut bins), Ok(8));
    assert_eq!(bins, [0, 2, 5, 1, 0, 4, 6, 3]);

    let (mut data, mut pilots) = ([0; 4], [0; 2]);
    assert_eq!(map.demap(&bins, &mut data, &mut pilots), Ok(2));
    assert_eq!((data, pilots), ([1, 2, 3, 4], [5, 6]));
}

#[test]
fn errors_leave_outputs_unchanged() {
    let map = ResourceMap::new(8, &DATA, &PILOTS).unwrap();
    let incomplete = Err(PhyError::InvalidParameter("incomplete block"));
    let short = |required, provided| Err(PhyError::BufferTooSmall { required, provided });

    let mut bins = [99; 8];
    assert_eq!(map.map(&[1, 2], &[5], &mut bins), incomplete);
    assert_eq!(
        map.map(&[1, 2, 3], &[5, 6], &mut bins),
        Err(PhyError::InvalidParameter("pilot count"))
    );
    assert_eq!(map.map(&[1, 2, 3], &[5], &mut bins[..7]), short(8, 7));
    assert_eq!(bins, [99; 8]);

    let (mut data, mut pilots) = ([99; 3], [99; 1]);
    assert_eq!(map.demap(&[0; 7], &mut data, &mut pilots), incomplete);
    assert_eq!(map.demap(&[0; 8], &mut data[..2], &mut pilots), short(3, 2));
    assert_eq!(map.demap(&[0; 8], &mut data, &mut []), short(1, 0));
    assert_eq!((data, pilots), ([99; 3], [99; 1]));
}
