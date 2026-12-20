use sdr_dsp::Iq32;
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
            assert!(delta.abs() < 0.2);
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
