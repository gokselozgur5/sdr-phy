use sdr_dsp::Iq32;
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
