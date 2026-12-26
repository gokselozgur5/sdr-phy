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
