use sdr_channel::snr_est::{measure_sample_snr, SnrRatio};
use sdr_dsp::Iq32;

fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

#[test]
fn interval_separates_signal_and_residual_power() {
    let reference = [
        iq(9.0, 9.0),
        iq(1.0, 0.0),
        iq(0.0, 1.0),
        iq(8.0, -8.0),
    ];
    let observed = [
        iq(-7.0, 3.0),
        iq(1.0, 1.0),
        iq(0.0, 0.0),
        iq(4.0, 4.0),
    ];
    let measured = measure_sample_snr(&reference, &observed, 1, 2).unwrap();
    assert_eq!(measured.signal_power, 1.0);
    assert_eq!(measured.residual_power, 1.0);
    assert_eq!(measured.ratio, SnrRatio::Finite(1.0));
}
