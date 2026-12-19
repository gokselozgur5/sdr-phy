use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_4, PI};

use sdr_dsp::RrcDesign;

#[test]
fn reference_designs_have_symmetric_unit_energy_taps() {
    for roll_off in [0.25, 0.35] {
        let design = RrcDesign::new(roll_off, 8, 10).unwrap();
        assert_eq!(design.tap_count(), 81);
        assert_eq!(design.group_delay(), 40);

        let mut output = [f32::NAN; 82];
        design.write_taps(&mut output).unwrap();
        assert!(output[81].is_nan());
        let taps = &output[..81];
        assert!(taps.iter().all(|tap| tap.is_finite()));
        assert!(taps.iter().eq(taps.iter().rev()));
        let energy: f64 = taps.iter().map(|&tap| f64::from(tap).powi(2)).sum();
        assert!((energy - 1.0).abs() < 1e-5);
    }
}

#[test]
fn singular_taps_match_the_analytic_ratio_at_adjacent_roll_offs() {
    let roll_off = 0.25_f64;
    let center = 1.0 + roll_off * (4.0 / PI - 1.0);
    let angle = FRAC_PI_4 / roll_off;
    let singular = roll_off
        * FRAC_1_SQRT_2
        * ((1.0 + 2.0 / PI) * angle.sin() + (1.0 - 2.0 / PI) * angle.cos());

    for bits in roll_off.to_bits() - 1..=roll_off.to_bits() + 1 {
        let design = RrcDesign::new(f64::from_bits(bits), 8, 10).unwrap();
        let mut taps = [0.0; 81];
        design.write_taps(&mut taps).unwrap();
        assert!(taps[40] > 0.0);
        for index in [32, 48] {
            let ratio = f64::from(taps[index]) / f64::from(taps[40]);
            assert!((ratio - singular / center).abs() < 1e-7);
        }
    }
}
