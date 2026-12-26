use sdr_dsp::{Iq32, PhyError};
use sdr_viz::ConstellationDensity;

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

#[test]
fn coincident_points_slide_out_and_outside_points_stay_explicit() {
    let mut density = ConstellationDensity::new(2, 1.0, 3).unwrap();
    density.push(&[iq(0.5, 0.5), iq(0.5, 0.5), iq(-0.5, -0.5)]);
    assert_eq!(density.counts(), [1, 0, 0, 2]);
    assert_eq!(density.outside(), 0);
    density.push(&[iq(2.0, 0.0)]);
    assert_eq!(density.counts(), [1, 0, 0, 1]);
    assert_eq!(density.outside(), 1);
}

#[test]
fn rows_follow_the_imaginary_axis() {
    let mut density = ConstellationDensity::new(2, 1.0, 1).unwrap();
    density.push(&[iq(0.5, -0.5)]);
    assert_eq!(density.counts(), [0, 1, 0, 0]);
}

#[test]
fn totals_match_the_window_after_every_push_and_reset() {
    let samples = [
        iq(-1.0, -1.0),
        iq(1.0, 0.0),
        iq(f32::NAN, 0.0),
        iq(0.0, 1.0),
        iq(0.99999994, 0.99999994),
        iq(0.0, f32::INFINITY),
        iq(0.0, 0.0),
        iq(-2.0, 0.0),
    ];
    let mut density = ConstellationDensity::new(2, 1.0, 3).unwrap();
    let mut finite = 0;
    for sample in samples {
        density.push(&[sample]);
        finite += usize::from(sample.re.is_finite() && sample.im.is_finite());
        let binned: u32 = density.counts().iter().sum();
        assert_eq!(binned as usize + density.outside(), finite.min(3));
    }
    assert_eq!(density.counts(), [0, 0, 0, 2]);
    assert_eq!(density.outside(), 1);
    density.reset();
    assert_eq!(density.counts(), [0; 4]);
    assert_eq!(density.outside(), 0);
}

#[test]
fn unusable_parameters_are_rejected() {
    let cases = [
        (0, 1.0, 1, "side"),
        (usize::MAX, 1.0, 1, "side"),
        (1 << (usize::BITS / 2 - 1), 1.0, 1, "side"),
        (2, 0.0, 1, "extent"),
        (2, -1.0, 1, "extent"),
        (2, f32::NAN, 1, "extent"),
        (2, f32::INFINITY, 1, "extent"),
        (2, 1.0, 0, "window"),
        (2, 1.0, usize::MAX, "window"),
    ];
    for (side, extent, window, name) in cases {
        let error = ConstellationDensity::new(side, extent, window).err();
        assert_eq!(error, Some(PhyError::InvalidParameter(name)));
    }
}

#[test]
fn points_on_a_lower_bin_edge_belong_to_that_bin() {
    for side in [22_u8, 50, 100] {
        let extent = f32::from(side);
        let side = usize::from(side);
        let mut density = ConstellationDensity::new(side, extent, 1).unwrap();
        for bin in 0..side {
            let edge = 2.0 * bin as f32 - extent;
            density.push(&[iq(edge, -extent)]);
            assert_eq!(density.counts()[bin], 1, "column {bin} of {side}");
            density.push(&[iq(-extent, edge)]);
            assert_eq!(density.counts()[bin * side], 1, "row {bin} of {side}");
        }
    }
}
