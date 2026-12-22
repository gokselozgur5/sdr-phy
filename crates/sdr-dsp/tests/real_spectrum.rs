use sdr_dsp::{DspBlock, Fft, Iq32, RealSpectrum};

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
