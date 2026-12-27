//! Acceptance checks for the offline IQ inspection example.

#[allow(dead_code)]
#[path = "../examples/dist_example.rs"]
mod dist_example;

use dist_example::{inspect, InspectError};
use sdr_cli::iqfile::IqFileError;

#[test]
fn checked_in_recording_reports_count_and_mean_power() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/data/tiny.cu8");
    let (samples, power) = inspect(path).expect("inspect tiny.cu8");
    assert_eq!(samples, 3);
    assert!((power - 2.0).abs() < 1e-9, "power={power}");
}

#[test]
fn cs16_is_rejected_before_the_file_is_opened() {
    // The file does not exist, so an attempted open would report I/O instead.
    let result = inspect("no_such_recording.cs16");
    assert!(matches!(result, Err(InspectError::UnsupportedSampleType)));
}

#[test]
fn truncated_recording_is_an_error_not_a_shorter_result() {
    let name = format!("sdr-cli-430-odd-{}.cu8", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, [0_u8, 255, 128]).expect("write the truncated recording");
    let result = inspect(&path);
    std::fs::remove_file(&path).expect("remove the truncated recording");
    let expected = matches!(
        result,
        Err(InspectError::Read(IqFileError::IncompletePair {
            offset: 2
        }))
    );
    assert!(expected, "result={result:?}");
}
