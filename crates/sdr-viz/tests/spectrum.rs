use sdr_dsp::{Iq32, PhyError};
use sdr_viz::{Spectrum, DISPLAY_FLOOR_DB};

#[test]
fn overlapping_frames_calibrate_a_half_amplitude_positive_tone() {
    let period = [
        Iq32 { re: 0.5, im: 0.0 },
        Iq32 { re: 0.0, im: 0.5 },
        Iq32 { re: -0.5, im: 0.0 },
        Iq32 { re: 0.0, im: -0.5 },
    ];
    let samples = period.repeat(3);
    let rows = Spectrum::new(8, 2).unwrap().rows(&samples[..11]).unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(row.len(), 8);
        for (index, power_db) in row.into_iter().enumerate() {
            if index == 2 {
                assert!((power_db + 6.0206).abs() < 0.0001);
            } else {
                assert_eq!(power_db, DISPLAY_FLOOR_DB);
            }
        }
    }
}

#[test]
fn silence_has_a_finite_floor_and_short_input_is_rejected() {
    let silent_frame = [Iq32::default(); 4];
    let mut spectrum = Spectrum::new(4, 2).unwrap();
    assert_eq!(
        spectrum.rows(&silent_frame[..3]),
        Err(PhyError::InvalidParameter("length"))
    );
    let rows = spectrum.rows(&silent_frame).unwrap();
    assert_eq!(rows, vec![vec![-120.0; 4]]);
}

#[test]
fn a_single_impulse_leaves_the_second_overlapping_frame() {
    let mut samples = [Iq32::default(); 6];
    samples[0].re = 1.0;
    let rows = Spectrum::new(4, 2).unwrap().rows(&samples).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[0]
        .iter()
        .all(|&power| (power + 12.0412).abs() < 0.0001));
    assert_eq!(rows[1], vec![DISPLAY_FLOOR_DB; 4]);
}

#[test]
fn nonfinite_samples_are_rejected() {
    let mut imaginary_nan = [Iq32::default(); 8];
    imaginary_nan[3].im = f32::NAN;
    let mut real_infinity = [Iq32::default(); 8];
    real_infinity[3].re = f32::INFINITY;
    let mut nan_in_tail = [Iq32::default(); 11];
    nan_in_tail[10].re = f32::NAN;
    let mut spectrum = Spectrum::new(8, 2).unwrap();
    for samples in [&imaginary_nan[..], &real_infinity, &nan_in_tail] {
        assert_eq!(
            spectrum.rows(samples),
            Err(PhyError::InvalidParameter("sample"))
        );
    }
}

#[test]
fn overflowing_transforms_are_rejected() {
    let frame = |value| {
        [Iq32 {
            re: value,
            im: value,
        }; 8]
    };
    let mut spectrum = Spectrum::new(8, 8).unwrap();
    for value in [f32::MAX, 1.0e38] {
        assert_eq!(
            spectrum.rows(&frame(value)),
            Err(PhyError::InvalidParameter("sample"))
        );
    }
    let rows = spectrum.rows(&frame(1.0e37)).unwrap();
    assert!((rows[0][0] - 743.0103).abs() < 0.001);
}
