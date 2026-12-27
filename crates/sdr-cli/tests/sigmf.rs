use sdr_cli::sigmf::{select_interval, Annotation, CaptureSegment, RecordingMeta, SigmfError};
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

#[test]
fn selection_before_the_first_capture_is_named() {
    let recording = meta(&[4, 8]);
    assert_eq!(
        select_interval(&recording, &SAMPLES, 0, 4),
        Err(SigmfError::SelectionBeforeFirstCapture { start: 0, first: 4 })
    );
    assert!(select_interval(&recording, &SAMPLES, 4, 4).is_ok());
}

#[test]
fn selection_keeps_sample_rate_and_clipped_annotations() {
    let annotation = |sample_start, sample_count| Annotation {
        sample_start,
        sample_count,
    };
    let mut recording = meta(&[0]);
    recording.annotations = vec![annotation(2, 4), annotation(0, 4), annotation(6, 4)];
    let selected = select_interval(&recording, &SAMPLES, 4, 4).expect("select");
    assert_eq!(selected.sample_rate_hz, 48_000.0);
    assert_eq!(
        selected.annotations,
        vec![annotation(4, 2), annotation(6, 2)]
    );
}
