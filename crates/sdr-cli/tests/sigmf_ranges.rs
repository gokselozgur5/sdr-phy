use sdr_cli::sigmf::{
    select_interval, Annotation, CaptureSegment, IntervalSegment, RecordingMeta, SigmfError,
};
use sdr_dsp::Iq32;

fn ramp(count: usize) -> Vec<Iq32> {
    (0..count)
        .map(|index| Iq32 {
            re: index as f32,
            im: -(index as f32),
        })
        .collect()
}

#[test]
fn splits_interval_across_center_frequency_change() {
    let recording = ramp(16);
    let meta = RecordingMeta {
        sample_rate_hz: 1_024_000.0,
        captures: vec![
            CaptureSegment {
                sample_start: 0,
                frequency_hz: 100_000_000.0,
            },
            CaptureSegment {
                sample_start: 8,
                frequency_hz: 433_000_000.0,
            },
        ],
        annotations: vec![Annotation {
            sample_start: 2,
            sample_count: 4,
        }],
    };
    let selected = select_interval(&meta, &recording, 6, 6).expect("select");
    assert_eq!(selected.samples, recording[6..12]);
    assert_eq!(
        selected.segments,
        vec![
            IntervalSegment {
                sample_start: 6,
                sample_count: 2,
                frequency_hz: 100_000_000.0,
            },
            IntervalSegment {
                sample_start: 8,
                sample_count: 4,
                frequency_hz: 433_000_000.0,
            },
        ]
    );
}

#[test]
fn rejects_bad_offsets_annotations_and_missing_rate() {
    let recording = ramp(16);
    let mut meta = RecordingMeta {
        sample_rate_hz: 1_024_000.0,
        captures: vec![
            CaptureSegment {
                sample_start: 8,
                frequency_hz: 100_000_000.0,
            },
            CaptureSegment {
                sample_start: 4,
                frequency_hz: 433_000_000.0,
            },
        ],
        annotations: Vec::new(),
    };
    assert_eq!(
        select_interval(&meta, &recording, 0, 4),
        Err(SigmfError::DecreasingCaptureOffset { index: 1 })
    );

    meta.captures[0].sample_start = 0;
    meta.captures[1].sample_start = 8;
    meta.annotations = vec![Annotation {
        sample_start: 12,
        sample_count: 8,
    }];
    assert_eq!(
        select_interval(&meta, &recording, 0, 4),
        Err(SigmfError::AnnotationBeyondDataset { index: 0 })
    );

    meta.annotations.clear();
    meta.sample_rate_hz = 0.0;
    assert_eq!(
        select_interval(&meta, &recording, 0, 4),
        Err(SigmfError::InvalidParameter("sample_rate"))
    );
}
