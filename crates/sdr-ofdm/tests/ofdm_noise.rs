use sdr_dsp::{Iq32, PhyError};
use sdr_ofdm::ResourceMap;

fn iq<const N: usize>(bins: [(f32, f32); N]) -> [Iq32; N] {
    bins.map(|(re, im)| Iq32 { re, im })
}

#[test]
fn averages_power_over_unused_bins_only() {
    let map = ResourceMap::new(4, &[1], &[2]).unwrap();
    let bins = iq([(3.0, 4.0), (100.0, 0.0), (0.0, 100.0), (1.0, 0.0)]);
    assert_eq!(map.noise_variance(&bins), Ok(13.0));
}

#[test]
fn rejects_layout_without_unused_bins() {
    let map = ResourceMap::new(2, &[0], &[1]).unwrap();
    let got = map.noise_variance(&iq([(1.0, 0.0), (0.0, 1.0)]));
    assert!(matches!(got, Err(PhyError::InvalidParameter(_))));
}

#[test]
fn recovers_a_synthetic_floor_across_symbols() {
    let map = ResourceMap::new(4, &[1], &[2]).unwrap();
    // Unused bins 0 and 3 carry power 4 in one symbol and 16 in the next.
    #[rustfmt::skip]
    let bins = iq([
        (2.0, 0.0), (50.0, 0.0), (0.0, 50.0), (0.0, -2.0),
        (0.0, 4.0), (50.0, 0.0), (0.0, 50.0), (-4.0, 0.0),
    ]);
    assert_eq!(map.noise_variance(&bins), Ok(10.0));
}

#[test]
fn rejects_empty_and_incomplete_input() {
    let map = ResourceMap::new(4, &[1], &[2]).unwrap();
    for len in [0, 3, 5] {
        let got = map.noise_variance(&vec![Iq32 { re: 1.0, im: 0.0 }; len]);
        assert!(matches!(got, Err(PhyError::InvalidParameter(_))));
    }
}

#[test]
fn rejects_non_finite_estimate() {
    let map = ResourceMap::new(4, &[1], &[]).unwrap();
    // The second mean is finite in f64 but does not fit in f32.
    for value in [f32::NAN, 1e30] {
        let got = map.noise_variance(&iq([(value, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]));
        assert!(matches!(got, Err(PhyError::InvalidParameter(_))));
    }
    // Data bins are never read.
    let bins = iq([(0.0, 0.0), (f32::NAN, 0.0), (0.0, 0.0), (0.0, 0.0)]);
    assert_eq!(map.noise_variance(&bins), Ok(0.0));
}

#[test]
fn excluded_bins_do_not_count() {
    let map = ResourceMap::new(16, &[1, 2], &[3, 4]).unwrap();
    let map = map.with_excluded(&[0]).unwrap();
    let mut bins = [Iq32 { re: 0.0, im: 0.0 }; 16];
    bins[0].re = 1.0;
    assert_eq!(map.noise_variance(&bins), Ok(0.0));
    // 121 over the 11 unused bins that are left.
    bins[5].re = 11.0;
    assert_eq!(map.noise_variance(&bins), Ok(11.0));
}

#[test]
fn rejects_bad_excluded_bins() {
    let map = ResourceMap::new(4, &[1], &[2]).unwrap();
    // Out of range, repeated, also data, also pilot.
    for excluded in [&[4][..], &[0, 0], &[1], &[2]] {
        let got = map.with_excluded(excluded);
        assert!(matches!(got, Err(PhyError::InvalidParameter(_))));
    }
}

#[test]
fn rejects_exclusion_of_every_unused_bin() {
    let map = ResourceMap::new(4, &[1], &[2]).unwrap();
    let map = map.with_excluded(&[0, 3]).unwrap();
    let got = map.noise_variance(&[Iq32 { re: 1.0, im: 0.0 }; 4]);
    assert!(matches!(got, Err(PhyError::InvalidParameter(_))));
}
