use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};

fn tone(angle: f64) -> Iq32 {
    Iq32 {
        re: angle.cos() as f32,
        im: angle.sin() as f32,
    }
}

fn assert_symbol(actual: Iq32, reference: Iq32) {
    assert!((actual.re - reference.re).abs() < 1e-4, "{actual:?}");
    assert!((actual.im - reference.im).abs() < 1e-4, "{actual:?}");
}

#[test]
fn tracks_signed_frequency_offsets_against_reference_symbols() {
    let gains = CostasGains::new(0.22, 0.018, 0.2).unwrap();
    for (psk, phases) in [
        (Psk::Bpsk, [0.0, PI, PI, 0.0]),
        (
            Psk::Qpsk,
            std::array::from_fn(|i| FRAC_PI_4 + i as f64 * FRAC_PI_2),
        ),
    ] {
        for frequency in [-0.071, 0.093] {
            let mut pll = CostasLoop::new(psk, gains);
            let input: [Iq32; 384] =
                std::array::from_fn(|i| tone(phases[i % 4] + 0.23 + i as f64 * frequency));
            let mut output = [Iq32::default(); 384];
            assert_eq!(pll.process(&input, &mut output), Ok(input.len()));
            for (i, &sample) in output.iter().enumerate().skip(160) {
                assert_symbol(sample, tone(phases[i % 4]));
            }
            assert!((pll.frequency() - frequency).abs() < 1e-5);
        }
    }
}

#[test]
fn chunks_and_short_output_preserve_stream_state() {
    let gains = CostasGains::new(0.22, 0.018, 0.2).unwrap();
    let mut contiguous = CostasLoop::new(Psk::Qpsk, gains);
    let mut chunked = CostasLoop::new(Psk::Qpsk, gains);
    let input: [Iq32; 128] = std::array::from_fn(|i| tone(0.9 - i as f64 * 0.06));
    let mut expected = [Iq32::default(); 128];
    contiguous.process(&input, &mut expected).unwrap();

    let sentinel = tone(0.42);
    let mut actual = [sentinel; 129];
    chunked.process(&input[..37], &mut actual[..37]).unwrap();
    let frequency = chunked.frequency();
    assert_eq!(
        chunked.process(&input[37..40], &mut actual[37..39]),
        Err(sdr_dsp::PhyError::BufferTooSmall {
            required: 3,
            provided: 2,
        })
    );
    assert_eq!(actual[37..39], [sentinel; 2]);
    assert_eq!(chunked.frequency(), frequency);
    assert_eq!(chunked.process(&[], &mut actual[37..]), Ok(0));
    chunked.process(&input[37..], &mut actual[37..]).unwrap();
    assert_eq!(actual[..128], expected);
    assert_eq!(actual[128], sentinel);
    assert_eq!(chunked.frequency(), contiguous.frequency());

    chunked.reset();
    assert_eq!(chunked.frequency(), 0.0);
    assert_eq!(chunked.track(input[0]), input[0]);
}
