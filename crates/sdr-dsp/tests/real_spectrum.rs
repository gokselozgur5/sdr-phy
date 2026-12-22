use core::mem::size_of;
use sdr_dsp::{DspBlock, Fft, Iq32, PhyError, RealSpectrum};

#[test]
fn packs_positive_bins_and_reconstructs_the_full_transform() {
    let input = [1.0, 2.0, 3.0, 4.0];
    let complex_input = input.map(|re| Iq32 { re, im: 0.0 });
    let mut full = [Iq32::default(); 4];
    Fft::new(input.len())
        .unwrap()
        .process(&complex_input, &mut full)
        .unwrap();

    let mut packed = [Iq32::default(); 3];
    let mut spectrum = RealSpectrum::new(input.len()).unwrap();
    assert_eq!(spectrum.process(&input, &mut packed), Ok(3));

    let [dc, positive, nyquist] = packed;
    assert_eq!(dc, Iq32 { re: 10.0, im: 0.0 });
    assert_eq!(nyquist, Iq32 { re: -2.0, im: 0.0 });
    assert!((positive.re + 2.0).abs() < 1e-6);
    assert!((positive.im - 2.0).abs() < 1e-6);

    assert_eq!(packed, full[..3]);
    assert_eq!([dc, positive, nyquist, positive.conj()], full);
}

#[test]
fn validates_lengths_and_preserves_output_outside_written_bins() {
    for invalid in [0, 3] {
        assert!(matches!(
            RealSpectrum::new(invalid),
            Err(PhyError::InvalidParameter("length"))
        ));
    }

    let sentinel = Iq32 { re: 8.0, im: 9.0 };
    let mut output = [sentinel; 3];
    let mut spectrum = RealSpectrum::new(2).unwrap();
    assert_eq!(
        spectrum.process(&[1.0], &mut output),
        Err(PhyError::InvalidParameter("length"))
    );
    assert_eq!(
        spectrum.process(&[3.0, 2.0], &mut output[..1]),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1,
        })
    );
    assert_eq!(output, [sentinel; 3]);

    assert_eq!(spectrum.process(&[3.0, 2.0], &mut output), Ok(2));
    assert_eq!(
        output,
        [
            Iq32 { re: 5.0, im: 0.0 },
            Iq32 { re: 1.0, im: 0.0 },
            sentinel
        ]
    );
    assert_eq!(spectrum.process(&[0.0; 2], &mut output), Ok(2));
    assert_eq!(output[..2], [Iq32::default(); 2]);
}

#[test]
fn one_sample_produces_only_dc() {
    let mut spectrum = RealSpectrum::new(1).unwrap();
    let mut output = [Iq32::default(); 1];
    assert_eq!(spectrum.process(&[-2.0], &mut output), Ok(1));
    assert_eq!(output, [Iq32 { re: -2.0, im: 0.0 }]);
}

#[test]
fn rejects_a_length_that_exceeds_the_scratch_byte_limit() {
    let len = (isize::MAX as usize / size_of::<Iq32>()) + 1;
    assert!(len.is_power_of_two());
    assert!(matches!(
        RealSpectrum::new(len),
        Err(PhyError::InvalidParameter("length"))
    ));
}

#[test]
fn short_output_reports_the_packed_length() {
    let sentinel = Iq32 { re: 8.0, im: 9.0 };
    let mut output = [sentinel; 4];
    let mut spectrum = RealSpectrum::new(4).unwrap();
    assert_eq!(
        spectrum.process(&[1.0, 2.0, 3.0, 4.0], &mut output[..2]),
        Err(PhyError::BufferTooSmall {
            required: 3,
            provided: 2,
        })
    );
    assert_eq!(output, [sentinel; 4]);

    assert_eq!(spectrum.process(&[1.0, 2.0, 3.0, 4.0], &mut output), Ok(3));
    assert_eq!(output[3], sentinel);
}
