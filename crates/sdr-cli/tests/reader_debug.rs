//! Public readers of `sdr-cli` implement `Debug`.

use sdr_cli::iqfile::{IqFileError, IqFileReader};
use sdr_cli::pipe::PipeReader;
use sdr_cli::wav::WavReader;

fn assert_debug<T: std::fmt::Debug>() {}

#[test]
fn iq_file_open_error_can_be_expected() {
    let error = IqFileReader::open("unused.cu8", 0).expect_err("zero chunk");
    assert!(
        matches!(error, IqFileError::InvalidParameter("chunk_bytes")),
        "unexpected error: {error:?}"
    );
}

#[test]
fn readers_implement_debug() {
    assert_debug::<PipeReader<&[u8]>>();
    assert_debug::<WavReader>();
}
