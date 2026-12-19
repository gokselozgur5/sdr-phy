use sdr_dsp::Iq32;
use sdr_mod::{Psk, Qam16};

#[test]
fn matches_tabulated_nearest_bit_partitions() {
    let mut llrs = [0.0; 4];
    let variance = 0.25;
    let bpsk = Iq32 {
        re: -0.25,
        im: 0.75,
    };
    assert_eq!(Psk::Bpsk.demap_maxlog(&[bpsk], variance, &mut llrs), Ok(1));
    // Squared distances on I are 25/16 and 9/16 for zero and one.
    assert_eq!(llrs[0], -2.0);

    let a = std::f32::consts::FRAC_1_SQRT_2;
    let qpsk = Iq32 {
        re: 0.5 * a,
        im: -1.5 * a,
    };
    assert_eq!(Psk::Qpsk.demap_maxlog(&[qpsk], variance, &mut llrs), Ok(2));
    // Squared distances in units of a² are (1/4, 9/4) and (25/4, 1/4).
    for (actual, expected) in llrs.into_iter().zip([2.0, -6.0]) {
        assert!((actual - expected).abs() < 1e-6);
    }

    let a = 1.0 / 10.0_f32.sqrt();
    let qam = Iq32 {
        re: 2.5 * a,
        im: -1.5 * a,
    };
    assert_eq!(Qam16.demap_maxlog(&[qam], variance, &mut llrs), Ok(4));
    // Squared distances in units of a², listed as (zero, one):
    // I sign (1/4, 49/4), I magnitude (1/4, 9/4),
    // Q sign (25/4, 1/4), Q magnitude (9/4, 1/4).
    for (actual, expected) in llrs.into_iter().zip([2.4, 0.4, -1.2, -0.4]) {
        assert!((actual - expected).abs() < 1e-6);
    }
}
