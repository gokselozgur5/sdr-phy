use sdr_dsp::{Iq32, PhyError};
use sdr_mod::{Chirp, ChirpDemodulator};

#[test]
fn recovers_zero_midpoint_and_final_bins() {
    for spreading_factor in 7..=12 {
        let chirp = Chirp::new(spreading_factor, 125_000.0).unwrap();
        let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
        let chips = chirp.chips_per_symbol();
        let symbols = [0, (chips / 2) as u16, (chips - 1) as u16];
        let mut samples = vec![Iq32::default(); 3 * chips];
        chirp.modulate(&symbols, &mut samples).unwrap();
        let mut scratch = vec![Iq32::default(); 2 * chips];
        let mut recovered = [u16::MAX; 3];
        let written = demodulator.demodulate(&samples, &mut scratch, &mut recovered);
        assert_eq!(written, Ok(3));
        assert_eq!(recovered, symbols);
    }
}

#[test]
fn rejects_partial_windows_and_short_buffers_before_writing() {
    let chirp = Chirp::new(7, 125_000.0).unwrap();
    let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
    let mut samples = [Iq32::default(); 384];
    chirp.modulate(&[0, 64, 127], &mut samples).unwrap();
    let mut scratch = [Iq32::default(); 256];
    let mut output = [u16::MAX; 3];
    for length in [127, 129] {
        assert_eq!(
            demodulator.demodulate(&samples[..length], &mut scratch, &mut output),
            Err(PhyError::InvalidParameter("sample count"))
        );
    }
    assert_eq!(
        demodulator.demodulate(&samples, &mut scratch, &mut output[..2]),
        Err(PhyError::BufferTooSmall {
            required: 3,
            provided: 2,
        })
    );
    assert_eq!(
        demodulator.demodulate(&samples, &mut scratch[..255], &mut output),
        Err(PhyError::BufferTooSmall {
            required: 256,
            provided: 255,
        })
    );
    assert_eq!(output, [u16::MAX; 3]);
}

#[test]
fn rejects_silent_or_non_finite_windows_before_writing() {
    let chirp = Chirp::new(7, 125_000.0).unwrap();
    let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
    let mut samples = [Iq32::default(); 256];
    chirp.modulate(&[127], &mut samples).unwrap();
    let mut scratch = [Iq32::default(); 256];
    let mut output = [u16::MAX; 2];
    assert_eq!(
        demodulator.demodulate(&samples, &mut scratch, &mut output),
        Err(PhyError::InvalidParameter("silent window"))
    );
    samples[200].im = f32::NAN;
    assert_eq!(
        demodulator.demodulate(&samples, &mut scratch, &mut output),
        Err(PhyError::InvalidParameter("samples"))
    );
    assert_eq!(output, [u16::MAX; 2]);
}

#[test]
fn recovers_bins_at_extreme_amplitudes() {
    let chirp = Chirp::new(7, 125_000.0).unwrap();
    let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
    for amplitude in [f32::MIN_POSITIVE, f32::MAX] {
        let mut samples = [Iq32::default(); 128];
        chirp.modulate(&[127], &mut samples).unwrap();
        for sample in &mut samples {
            sample.re *= amplitude;
            sample.im *= amplitude;
        }
        let mut scratch = [Iq32::default(); 256];
        let mut output = [u16::MAX; 1];
        assert_eq!(
            demodulator.demodulate(&samples, &mut scratch, &mut output),
            Ok(1)
        );
        assert_eq!(output, [127]);
    }
}

#[test]
fn equal_peaks_return_the_lower_bin() {
    let chirp = Chirp::new(7, 125_000.0).unwrap();
    let mut demodulator = ChirpDemodulator::new(chirp).unwrap();
    let mut base = [Iq32::default(); 128];
    chirp.modulate(&[0], &mut base).unwrap();
    // One impulse ties every bin; an opposed pair ties exactly the odd bins.
    let mut samples = [Iq32::default(); 256];
    samples[0] = base[0];
    samples[128] = base[0];
    samples[192] = Iq32 {
        re: -base[64].re,
        im: -base[64].im,
    };
    let mut scratch = [Iq32::default(); 256];
    let mut output = [u16::MAX; 2];
    assert_eq!(
        demodulator.demodulate(&samples, &mut scratch, &mut output),
        Ok(2)
    );
    assert_eq!(output, [0, 1]);
}
