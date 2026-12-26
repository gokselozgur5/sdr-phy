use sdr_fec::Whitener;

#[test]
fn resumes_at_a_bit_offset() {
    let mut whitener = Whitener::new(1).unwrap();
    whitener.advance(5);
    let mut output = [0];

    assert_eq!(whitener.apply(&[0], &mut output, 8), Ok(8));
    assert_eq!(output, [0x68]);
}

#[test]
fn zero_distance_keeps_the_position() {
    let mut whitener = Whitener::new(1).unwrap();
    whitener.advance(0);
    let mut output = [0; 2];

    assert_eq!(whitener.apply(&[0; 2], &mut output, 16), Ok(16));
    assert_eq!(output, [0x01, 0x8d]);
}
