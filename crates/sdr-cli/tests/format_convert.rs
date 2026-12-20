use sdr_cli::format_convert::{convert_pairs, ByteOrder, IqSampleFormat};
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
    assert_eq!(le_out[1], Iq32 { re: 0.0, im: 32767.0 / 32768.0 });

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
