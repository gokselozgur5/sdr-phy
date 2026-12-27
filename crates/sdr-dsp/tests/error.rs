use sdr_dsp::PhyError;

fn boxed() -> Result<(), Box<dyn std::error::Error>> {
    Err(PhyError::UncorrectableFrame)?;
    Ok(())
}

#[test]
fn phy_error_is_a_std_error() {
    let cases = [
        (
            PhyError::BufferTooSmall {
                required: 4,
                provided: 1,
            },
            "buffer too small: required 4, provided 1",
        ),
        (PhyError::InvalidParameter("hop"), "invalid parameter: hop"),
        (
            PhyError::CrcMismatch {
                expected: 0x1a,
                computed: 0xff,
            },
            "CRC mismatch: expected 0x0000001a, computed 0x000000ff",
        ),
        (PhyError::UncorrectableFrame, "uncorrectable frame"),
    ];
    for (error, message) in cases {
        let error: Box<dyn std::error::Error> = Box::new(error);
        assert_eq!(error.to_string(), message);
    }
    assert_eq!(boxed().unwrap_err().to_string(), "uncorrectable frame");
}
