use sdr_dsp::{Iq32, PhyError};
use sdr_mod::Chirp;

const TOL: f32 = 2e-6;

fn close(actual: Iq32, expected: Iq32) {
    assert!((actual.re - expected.re).abs() <= TOL && (actual.im - expected.im).abs() <= TOL);
}

fn phase(sample: Iq32) -> f64 {
    f64::from(sample.im).atan2(f64::from(sample.re))
}

#[test]
fn chirps_keep_count_offsets_and_phase_wrap() {
    for spreading_factor in 7..=12 {
        let chirp = Chirp::new(spreading_factor, 125_000.0).unwrap();
        let chips = 1usize << spreading_factor;
        assert_eq!(chirp.chips_per_symbol(), chips);
        let mut base = vec![Iq32::default(); chips];
        assert_eq!(chirp.modulate(&[0], &mut base), Ok(chips));
        close(base[0], Iq32 { re: 1.0, im: 0.0 });
        let mut wraps = 0usize;
        let mut previous = phase(base[0]);
        for sample in &base[1..] {
            assert!((sample.norm_sqr() - 1.0).abs() <= 4e-6);
            let current = phase(*sample);
            let mut delta = current - previous;
            if delta > core::f64::consts::PI {
                delta -= core::f64::consts::TAU;
                wraps += 1;
            } else if delta < -core::f64::consts::PI {
                delta += core::f64::consts::TAU;
                wraps += 1;
            }
            previous = current;
            assert!(delta.abs() <= core::f64::consts::PI + 1e-9);
        }
        assert!(wraps > 0);
        for symbol in [1_u16, (chips / 2) as u16, (chips - 1) as u16] {
            let mut output = vec![Iq32::default(); chips];
            assert_eq!(chirp.modulate(&[symbol], &mut output), Ok(chips));
            for (index, sample) in output.iter().enumerate() {
                close(*sample, base[(index + usize::from(symbol)) % chips]);
            }
            close(output[chips - usize::from(symbol)], base[0]);
        }
    }
}

#[test]
fn rejects_bad_symbols_and_bandwidth_before_filling() {
    let sentinel = Iq32 { re: 17.0, im: 9.0 };
    for spreading_factor in 7..=12 {
        let chirp = Chirp::new(spreading_factor, 125_000.0).unwrap();
        let chips = chirp.chips_per_symbol();
        let mut output = [sentinel; 8];
        assert_eq!(
            chirp.modulate(&[chips as u16], &mut output),
            Err(PhyError::InvalidParameter("symbol"))
        );
        assert_eq!(output, [sentinel; 8]);
        assert_eq!(
            chirp.modulate(&[0], &mut output[..chips.min(7)]),
            Err(PhyError::BufferTooSmall {
                required: chips,
                provided: chips.min(7),
            })
        );
        assert_eq!(output, [sentinel; 8]);
    }
    for bandwidth in [0.0, -125_000.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            Chirp::new(7, bandwidth),
            Err(PhyError::InvalidParameter("bandwidth"))
        );
    }
    assert_eq!(
        Chirp::new(6, 125_000.0),
        Err(PhyError::InvalidParameter("spreading factor"))
    );
    assert_eq!(
        Chirp::new(13, 125_000.0),
        Err(PhyError::InvalidParameter("spreading factor"))
    );
}

#[test]
fn bandwidth_is_kept() {
    let narrow = Chirp::new(7, 125e3).unwrap();
    let wide = Chirp::new(7, 500e3).unwrap();
    assert_ne!(narrow, wide);
    for (chirp, bandwidth, duration) in [(narrow, 125e3, 1.024e-3), (wide, 500e3, 0.256e-3)] {
        assert_eq!(chirp.bandwidth(), bandwidth);
        assert_eq!(chirp.sample_rate(), bandwidth);
        assert!((chirp.symbol_duration() - duration).abs() < 1e-15);
    }
}
