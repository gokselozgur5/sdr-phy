use sdr_cli::sigmf::{select_interval, CaptureSegment, RecordingMeta, SigmfError};
use sdr_dsp::Iq32;

fn meta(offsets: &[u64]) -> RecordingMeta {
    RecordingMeta {
        sample_rate_hz: 48_000.0,
        captures: offsets
            .iter()
            .map(|&sample_start| CaptureSegment {
                sample_start,
                frequency_hz: 100.0,
            })
            .collect(),
        annotations: Vec::new(),
    }
}

const SAMPLES: [Iq32; 16] = [Iq32 { re: 0.0, im: 0.0 }; 16];

#[test]
fn duplicate_capture_offsets_are_handled() {
    assert_eq!(
        select_interval(&meta(&[4, 4]), &SAMPLES, 4, 4),
        Err(SigmfError::DuplicateCaptureOffset { index: 1 })
    );
}
