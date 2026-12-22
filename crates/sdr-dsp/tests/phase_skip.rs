use sdr_dsp::{DspBlock, Iq32, NcoMixer};

const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };

fn sample(mixer: &mut NcoMixer) -> Iq32 {
    let mut output = [Iq32::default()];
    assert_eq!(mixer.process(&[ONE], &mut output), Ok(1));
    output[0]
}

fn assert_close(actual: Iq32, expected: Iq32) {
    assert!(
        (actual.re - expected.re).abs() < 1e-6,
        "{actual:?} != {expected:?}"
    );
    assert!(
        (actual.im - expected.im).abs() < 1e-6,
        "{actual:?} != {expected:?}"
    );
}

#[test]
fn skipping_matches_sequential_processing() {
    for (frequency, count) in [(1.3, 3), (-1.3, 65_539)] {
        let mut skipped = NcoMixer::new(8.0, frequency).unwrap();
        let mut sequential = NcoMixer::new(8.0, frequency).unwrap();
        assert_eq!(sample(&mut skipped), sample(&mut sequential));
        skipped.advance(count);
        for _ in 0..count {
            sample(&mut sequential);
        }
        for _ in 0..3 {
            assert_close(sample(&mut skipped), sample(&mut sequential));
        }
    }
}

#[test]
fn huge_skip_preserves_low_count_bits_and_wraps() {
    let mut mixer = NcoMixer::new(8.0, -2.0).unwrap();
    assert_close(sample(&mut mixer), ONE);
    mixer.advance(0);
    mixer.advance(usize::MAX - 3);
    assert_close(sample(&mut mixer), Iq32 { re: 0.0, im: -1.0 });
    mixer.advance(usize::MAX - 2);
    assert_close(sample(&mut mixer), Iq32 { re: 0.0, im: 1.0 });
    assert_close(sample(&mut mixer), ONE);
}
