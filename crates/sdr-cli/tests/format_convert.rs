use sdr_cli::format_convert::{
    convert_pairs, ByteOrder, FormatConverter, FormatError, IqSampleFormat,
};
use sdr_cli::iqfile::decode_cu8;
use sdr_dsp::Iq32;

#[test]
fn compares_extrema_and_midpoint_of_integer_fixtures() {
    let mut cu8_out = [Iq32::default(); 2];
    convert_pairs(
        IqSampleFormat::Cu8,
        ByteOrder::Little,
        &[0, 255, 127, 128],
        &mut cu8_out,
    )
    .expect("cu8 fixture");
    assert_eq!(cu8_out[0], Iq32 { re: -1.0, im: 1.0 });
    assert_eq!(
        cu8_out[1],
        Iq32 {
            re: decode_cu8(127),
            im: decode_cu8(128),
        }
    );

    let mut le_out = [Iq32::default(); 2];
    convert_pairs(
        IqSampleFormat::Cs16,
        ByteOrder::Little,
        &[0x00, 0x80, 0xff, 0x7f, 0x00, 0x00, 0xff, 0x7f],
        &mut le_out,
    )
    .expect("cs16 le fixture");
    assert_eq!(le_out[0].re, -1.0);
    assert_eq!(le_out[0].im, 32767.0 / 32768.0);
    assert_eq!(
        le_out[1],
        Iq32 {
            re: 0.0,
            im: 32767.0 / 32768.0
        }
    );

    let mut be_out = [Iq32::default(); 1];
    convert_pairs(
        IqSampleFormat::Cs16,
        ByteOrder::Big,
        &[0x80, 0x00, 0x7f, 0xff],
        &mut be_out,
    )
    .expect("cs16 be fixture");
    assert_eq!(be_out[0].re, -1.0);
    assert_eq!(be_out[0].im, 32767.0 / 32768.0);
}

#[test]
fn rejects_ambiguous_byte_order_and_keeps_pending_half_pair() {
    match FormatConverter::new(IqSampleFormat::Cs16, ByteOrder::Native) {
        Err(FormatError::AmbiguousByteOrder) => {}
        other => panic!("expected ambiguous byte order, got {other:?}"),
    }
    match convert_pairs(
        IqSampleFormat::Cs16,
        ByteOrder::Native,
        &[0x00, 0x80, 0xff, 0x7f],
        &mut [Iq32::default(); 1],
    ) {
        Err(FormatError::AmbiguousByteOrder) => {}
        other => panic!("expected ambiguous byte order, got {other:?}"),
    }

    let mut converter =
        FormatConverter::new(IqSampleFormat::Cs16, ByteOrder::Little).expect("explicit order");
    let mut output = [Iq32::default(); 1];
    assert_eq!(converter.push(&[0x00, 0x80], &mut output).expect("half"), 0);
    assert_eq!(converter.pending_len(), 2);
    assert_eq!(
        converter
            .push(&[0xff, 0x7f], &mut output)
            .expect("complete pair"),
        1
    );
    assert_eq!(converter.pending_len(), 0);
    assert_eq!(output[0].re, -1.0);
    assert_eq!(output[0].im, 32767.0 / 32768.0);
    converter.finish().expect("pair boundary");

    let mut cu8 = FormatConverter::new(IqSampleFormat::Cu8, ByteOrder::Little).expect("cu8");
    assert_eq!(cu8.push(&[0], &mut output).expect("cu8 half"), 0);
    assert_eq!(cu8.pending_len(), 1);
    assert_eq!(cu8.push(&[255], &mut output).expect("cu8 pair"), 1);
    assert_eq!(output[0], Iq32 { re: -1.0, im: 1.0 });
}
