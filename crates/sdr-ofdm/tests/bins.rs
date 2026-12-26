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
