use sdr_dsp::{Iq32, PhyError};
use sdr_ofdm::{equalize, estimate_pilots, CyclicPrefix, Equalizer, ResourceMap};

const fn iq(re: f32, im: f32) -> Iq32 {
    Iq32 { re, im }
}

const H: Iq32 = iq(0.5, -0.25);

#[test]
fn estimate_divides_the_received_pilot_by_the_sent_one() {
    let mut estimates = [iq(0.0, 0.0)];
    let count = estimate_pilots(&[iq(0.0, 1.0)], &[iq(0.25, 0.5)], &mut estimates);
    assert_eq!((count, estimates), (Ok(1), [H]));
}

#[test]
fn estimate_leaves_the_output_unchanged_on_error() {
    let mut estimates = [iq(7.0, 7.0); 2];
    let sent = [iq(1.0, 0.0), iq(0.0, 0.0)];
    assert!(estimate_pilots(&sent, &sent, &mut estimates).is_err());
    assert!(estimate_pilots(&sent[..1], &sent, &mut estimates).is_err());
    assert!(estimate_pilots(&sent, &sent, &mut estimates[..1]).is_err());
    assert_eq!(estimates, [iq(7.0, 7.0); 2]);
}

/// Equalize data bin 1 of a two-bin symbol whose pilot sits in bin 0.
fn one_bin(equalizer: Equalizer, gain: Iq32, received: Iq32) -> Iq32 {
    let map = ResourceMap::new(2, &[1], &[0]).unwrap();
    let mut data = [iq(9.0, 9.0)];
    let bins = [iq(0.0, 0.0), received];
    let count = equalize(&map, equalizer, &[gain], &bins, &mut data);
    assert_eq!(count, Ok(1));
    data[0]
}

#[test]
fn zero_forcing_and_mmse_match_the_scalar_reference() {
    let zero_forced = one_bin(Equalizer::ZeroForcing, H, H);
    assert_eq!(zero_forced, iq(1.0, 0.0));
    let mmse = one_bin(
        Equalizer::Mmse {
            noise_variance: 0.25,
        },
        H,
        H,
    );
    let power = H.re * H.re + H.im * H.im;
    let expected = power / (power + 0.25);
    assert!((mmse.re - expected).abs() < 1e-6 && mmse.im.abs() < 1e-6);
}

#[test]
fn data_bins_interpolate_between_pilots_and_hold_outside_them() {
    let map = ResourceMap::new(8, &[1, 4, 7], &[6, 2]).unwrap();
    let pilots = [iq(3.0, 0.0), iq(1.0, 0.0)];
    let bins = [iq(6.0, 0.0); 8];
    let mut data = [iq(0.0, 0.0); 3];
    let zf = Equalizer::ZeroForcing;
    let count = equalize(&map, zf, &pilots, &bins, &mut data);
    // Gains 1, 2 and 3; extrapolating would give 0.5 and 3.5 at the ends.
    let expected = [iq(6.0, 0.0), iq(3.0, 0.0), iq(2.0, 0.0)];
    assert_eq!((count, data), (Ok(3), expected));
}

#[test]
fn deep_fades_give_finite_output() {
    let mmse = |noise_variance| Equalizer::Mmse { noise_variance };
    for equalizer in [Equalizer::ZeroForcing, mmse(0.0), mmse(0.25)] {
        for gain in [iq(0.0, 0.0), iq(1e-44, 0.0)] {
            let data = one_bin(equalizer, gain, iq(f32::MAX, 1.0));
            assert!(data.re.is_finite() && data.im.is_finite());
        }
        assert_eq!(one_bin(equalizer, iq(0.0, 0.0), H), iq(0.0, 0.0));
    }
}

#[test]
fn equalize_leaves_the_output_unchanged_on_error() {
    let map = ResourceMap::new(4, &[1, 2], &[0]).unwrap();
    let (gains, bins) = ([H], [H; 8]);
    let mut data = [iq(9.0, 9.0); 2];
    let zf = Equalizer::ZeroForcing;
    let negative = Equalizer::Mmse {
        noise_variance: -1.0,
    };
    let (one, two) = (&bins[..4], &bins[..]);
    assert!(equalize(&map, negative, &gains, one, &mut data).is_err());
    assert!(equalize(&map, zf, &[], one, &mut data).is_err());
    assert!(equalize(&map, zf, &gains, two, &mut data).is_err());
    assert!(equalize(&map, zf, &gains, &bins[..3], &mut data).is_err());
    assert!(equalize(&map, zf, &gains, one, &mut data[..1]).is_err());
    assert_eq!(data, [iq(9.0, 9.0); 2]);
}

#[test]
fn interpolation_covers_the_imaginary_part() {
    let map = ResourceMap::new(8, &[3], &[2, 6]).unwrap();
    let pilots = [iq(1.0, 0.0), iq(1.0, 4.0)];
    let bins = [iq(2.0, 2.0); 8];
    let mut data = [iq(0.0, 0.0)];
    let zf = Equalizer::ZeroForcing;
    let count = equalize(&map, zf, &pilots, &bins, &mut data);
    // The gain at bin 3 is (1, 1).
    assert_eq!((count, data), (Ok(1), [iq(2.0, 0.0)]));
}

/// Error of subcarrier 1 sent as one through `h[k] = exp(-j*2*pi*k/64)`,
/// with subcarrier `k` stored in bin `(k + shift) mod 64`.
fn delay_error(shift: i32) -> f32 {
    let bin = |k: i32| (k + shift).rem_euclid(64) as usize;
    let h = |k: i32| {
        let (im, re) = (-std::f32::consts::TAU * k as f32 / 64.0).sin_cos();
        iq(re, im)
    };
    let subcarriers = [-21, -7, 7, 21];
    let (data_bins, pilot_bins) = ([bin(1)], subcarriers.map(bin));
    let map = ResourceMap::new(64, &data_bins, &pilot_bins).unwrap();
    let mut bins = [iq(0.0, 0.0); 64];
    bins[bin(1)] = h(1);
    let mut data = [iq(0.0, 0.0)];
    let (zf, pilots) = (Equalizer::ZeroForcing, subcarriers.map(h));
    let count = equalize(&map, zf, &pilots, &bins, &mut data);
    assert_eq!(count, Ok(1));
    (data[0].re - 1.0).hypot(data[0].im)
}

#[test]
fn frequency_order_interpolates_across_dc() {
    use std::f32::consts::PI;
    // Natural order holds h[7], so the output is exp(j*2*pi*6/64).
    let held = 2.0 * (PI * 6.0 / 64.0).sin();
    // Interpolating h[-7] and h[7] at 1 gives cos(14pi/64) - j*sin(14pi/64)/7.
    let (sin, re) = (14.0 * PI / 64.0).sin_cos();
    let (im, power) = (-sin / 7.0, re * re + sin * sin / 49.0);
    let (b, a) = (-PI / 32.0).sin_cos();
    let (x, y) = ((a * re + b * im) / power, (b * re - a * im) / power);
    let interpolated = (x - 1.0).hypot(y);
    assert!((held - 0.581).abs() < 1e-3 && (interpolated - 0.286).abs() < 1e-3);
    assert!((delay_error(0) - held).abs() < 1e-3);
    assert!((delay_error(32) - interpolated).abs() < 1e-3);
}

#[test]
fn equalize_takes_exactly_one_symbol() {
    let map = ResourceMap::new(4, &[1, 3], &[0, 2]).unwrap();
    let (bins, mut data) = ([H; 8], [iq(9.0, 9.0); 4]);
    let zf = Equalizer::ZeroForcing;
    for len in [8, 3, 0] {
        let result = equalize(&map, zf, &[H; 2], &bins[..len], &mut data);
        assert_eq!(
            result,
            Err(PhyError::InvalidParameter("one symbol")),
            "{len}"
        );
    }
    assert_eq!(data, [iq(9.0, 9.0); 4]);
}

/// Relative error of a flat channel seen `advance` samples early, bin `k + shift`.
fn advanced_error(shift: i32, advance: usize) -> f32 {
    let bin = |k: i32| (k + shift).rem_euclid(64) as usize;
    let ramp = |k: i32| {
        let turns = k as f32 * advance as f32 / 64.0;
        let (im, re) = (-std::f32::consts::TAU * turns).sin_cos();
        iq(re, im)
    };
    let pilot_k = [-21, -7, 7, 21];
    let data_k: Vec<i32> = (-26..=26)
        .filter(|k| *k != 0 && !pilot_k.contains(k))
        .collect();
    let symbol = |k: i32| {
        let axis = |bit: i32| if k & bit == 0 { 0.5_f32 } else { -0.5 };
        iq(axis(1), axis(2))
    };
    let mut bins = [iq(0.0, 0.0); 64];
    for &k in &data_k {
        let (s, h) = (symbol(k), ramp(k));
        bins[bin(k)] = iq(s.re * h.re - s.im * h.im, s.re * h.im + s.im * h.re);
    }
    for k in pilot_k {
        bins[bin(k)] = ramp(k);
    }
    let framing = CyclicPrefix::new(64, 16).unwrap();
    framing.remove_early_ramp(advance, &mut bins).unwrap();
    let data_bins: Vec<usize> = data_k.iter().map(|&k| bin(k)).collect();
    let pilot_bins = pilot_k.map(bin);
    let map = ResourceMap::new(64, &data_bins, &pilot_bins).unwrap();
    let mut gains = [iq(0.0, 0.0); 4];
    estimate_pilots(&[iq(1.0, 0.0); 4], &pilot_bins.map(|b| bins[b]), &mut gains).unwrap();
    let mut out = vec![iq(0.0, 0.0); data_k.len()];
    equalize(&map, Equalizer::ZeroForcing, &gains, &bins, &mut out).unwrap();
    let miss = |(v, &k): (&Iq32, &i32)| (v.re - symbol(k).re).hypot(v.im - symbol(k).im);
    let error: f32 = out.iter().zip(&data_k).map(|p| miss(p).powi(2)).sum();
    error / (0.5 * data_k.len() as f32) // every symbol has power 0.5
}

#[test]
fn advanced_window_is_equalized() {
    for advance in [1, 2, 8] {
        for shift in [0, 32] {
            let error = advanced_error(shift, advance);
            assert!(error < 1e-4, "advance {advance} shift {shift}: {error}");
        }
    }
}

#[test]
fn ramp_removal_leaves_the_bins_unchanged_on_error() {
    let framing = CyclicPrefix::new(4, 1).unwrap();
    let mut bins = [H; 6];
    let advance = framing.remove_early_ramp(2, &mut bins[..4]);
    let expected = PhyError::InvalidParameter("cyclic prefix advance");
    assert_eq!(advance, Err(expected));
    let partial = framing.remove_early_ramp(1, &mut bins);
    let expected = PhyError::InvalidParameter("incomplete block");
    assert_eq!(partial, Err(expected));
    assert_eq!(bins, [H; 6]);
}
