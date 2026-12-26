use sdr_dsp::Iq32;
use sdr_mod::{EvmReport, Qam16};

/// Grid step of the unit-energy 16-QAM points at odd multiples of 1/sqrt(10).
const STEP: f32 = 0.316_227_77;

fn offset(i: f32, q: f32) -> Iq32 {
    Iq32 {
        re: i * STEP + 0.05,
        im: q * STEP - 0.02,
    }
}

#[test]
fn equal_errors_on_inner_and_corner_points_share_one_normalization() {
    let symbols = [offset(1.0, -1.0), offset(-3.0, 3.0)];
    let mut report = EvmReport::default();
    assert_eq!(Qam16.measure_evm(&symbols, &mut report), Ok(2));

    // The constellation mean power is one, so each region EVM equals |e|.
    let expected = 0.0029_f64.sqrt();
    for region in [report.inner, report.corner] {
        assert_eq!(region.symbols, 1);
        assert!((region.evm.unwrap() - expected).abs() < 1e-6);
    }
    assert_eq!(report.edge.symbols, 0);
    assert_eq!(report.edge.evm, None);
}

#[test]
fn region_energies_sum_to_the_aggregate_and_empty_regions_stay_explicit() {
    let symbols = [
        offset(1.0, 1.0),
        offset(-3.0, 1.0),
        offset(1.0, -3.0),
        offset(3.0, 3.0),
    ];
    let mut report = EvmReport::default();
    assert_eq!(Qam16.measure_evm(&symbols, &mut report), Ok(4));
    let regions = [report.inner, report.edge, report.corner];
    assert_eq!(regions.map(|region| region.symbols), [1, 2, 1]);
    let sum: f64 = regions.iter().map(|region| region.error_energy).sum();
    assert!((sum - report.total.error_energy).abs() < 1e-9);
    assert!((report.total.error_energy - 4.0 * 0.0029).abs() < 1e-6);
    assert_eq!(report.total.symbols, 4);

    assert_eq!(Qam16.measure_evm(&[], &mut report), Ok(0));
    assert_eq!(report, EvmReport::default());
    assert_eq!(report.total.evm, None);
}

#[test]
fn non_finite_symbols_leave_the_report_unchanged() {
    let mut report = EvmReport::default();
    Qam16.measure_evm(&[offset(1.0, 1.0)], &mut report).unwrap();
    let before = report;
    let bad = Iq32 {
        re: f32::NAN,
        im: 0.0,
    };
    assert!(Qam16
        .measure_evm(&[offset(3.0, 3.0), bad], &mut report)
        .is_err());
    assert_eq!(report, before);
}

#[test]
fn boundary_neighbors_split_and_edge_and_total_use_mean_power() {
    let mut levels = [Iq32::default()];
    Qam16.map_bits(&[0, 0, 0, 1], &mut levels).unwrap();
    let (outer, inner) = (levels[0].re, levels[0].im);
    let boundary = 0.5 * (f64::from(outer) + f64::from(inner));
    let mut below = boundary as f32;
    while f64::from(below) > boundary {
        below = below.next_down();
    }
    let mut above = below;
    while f64::from(above) <= boundary {
        above = above.next_up();
    }
    let symbols = [
        Iq32 {
            re: below,
            im: -below,
        },
        Iq32 {
            re: above,
            im: -below,
        },
        Iq32 {
            re: above,
            im: -above,
        },
    ];
    let mut report = EvmReport::default();
    assert_eq!(Qam16.measure_evm(&symbols, &mut report), Ok(3));
    // Each axis is half a grid step of 2/sqrt(10) from its point.
    let expected = 0.2_f64.sqrt();
    for region in [report.inner, report.edge, report.corner] {
        assert_eq!(region.symbols, 1);
        assert!((region.evm.unwrap() - expected).abs() < 1e-6);
    }
    assert!((report.total.evm.unwrap() - expected).abs() < 1e-6);
}
