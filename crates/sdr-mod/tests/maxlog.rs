use sdr_dsp::{Iq32, PhyError};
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

#[test]
fn ties_are_positive_zero_and_extreme_llrs_are_finite() {
    let origin = Iq32 { re: -0.0, im: 0.0 };
    let offset = Iq32 { re: 0.25, im: -0.5 };
    let extreme = Iq32 {
        re: f32::MAX,
        im: -f32::MAX,
    };
    let mut llrs = [0.0; 12];
    // For unit symbol energy, variance is 1 / (2 * bits * Eb/N0).
    for variance in [0.5, 0.05, f32::from_bits(1), f32::MAX] {
        assert_eq!(
            Psk::Bpsk.demap_maxlog(&[origin, offset, extreme], variance, &mut llrs),
            Ok(3)
        );
        assert_eq!(llrs[0].to_bits(), 0);
        assert!(llrs[..3].iter().all(|llr| llr.is_finite()));
    }
    for variance in [0.25, 0.025, f32::from_bits(1), f32::MAX] {
        assert_eq!(
            Psk::Qpsk.demap_maxlog(&[origin, offset, extreme], variance, &mut llrs),
            Ok(6)
        );
        assert_eq!([llrs[0].to_bits(), llrs[1].to_bits()], [0, 0]);
        assert!(llrs[..6].iter().all(|llr| llr.is_finite()));
    }
    for variance in [
        0.125 * 10.0_f32.powf(-0.4),
        0.125 * 10.0_f32.powf(-1.4),
        f32::from_bits(1),
        f32::MAX,
    ] {
        assert_eq!(
            Qam16.demap_maxlog(&[origin, offset, extreme], variance, &mut llrs),
            Ok(12)
        );
        assert_eq!([llrs[0].to_bits(), llrs[2].to_bits()], [0, 0]);
        assert!(llrs.iter().all(|llr| llr.is_finite()));
    }
    assert_eq!(
        Qam16.demap_maxlog(&[extreme], f32::from_bits(1), &mut llrs),
        Ok(4)
    );
    assert_eq!(llrs[..4], [f32::MAX, f32::MAX, -f32::MAX, f32::MAX]);
}

#[test]
fn demapping_errors_preserve_output_for_retry() {
    let symbols = [Iq32 { re: 0.5, im: -0.5 }; 2];
    let mut output = [42.0; 9];
    assert_eq!(
        Qam16.demap_maxlog(&symbols, 0.25, &mut output[..7]),
        Err(PhyError::BufferTooSmall {
            required: 8,
            provided: 7,
        })
    );
    for variance in [0.0, -1.0, f32::INFINITY, f32::NAN] {
        assert_eq!(
            Qam16.demap_maxlog(&symbols, variance, &mut output),
            Err(PhyError::InvalidParameter("noise variance"))
        );
    }
    for invalid in [
        Iq32 {
            re: f32::NAN,
            im: 0.0,
        },
        Iq32 {
            re: 0.0,
            im: f32::NEG_INFINITY,
        },
    ] {
        assert_eq!(
            Qam16.demap_maxlog(&[symbols[0], invalid], 0.25, &mut output),
            Err(PhyError::InvalidParameter("symbols"))
        );
    }
    assert_eq!(output, [42.0; 9]);
    assert_eq!(Qam16.demap_maxlog(&[], 0.25, &mut output), Ok(0));
    assert_eq!(output, [42.0; 9]);
    assert_eq!(Qam16.demap_maxlog(&symbols, 0.25, &mut output), Ok(8));
    assert_eq!(output[..4], output[4..8]);
    assert_eq!(output[8], 42.0);
}
