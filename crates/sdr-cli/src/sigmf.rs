//! Capture-segment metadata used when selecting recorded IQ samples.

use sdr_dsp::Iq32;

/// One capture segment keyed by its first sample offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaptureSegment {
    /// First sample covered by this capture.
    pub sample_start: u64,
    /// Center frequency in hertz for samples in this capture.
    pub frequency_hz: f64,
}

/// One sample-indexed annotation on a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Annotation {
    /// First annotated sample.
    pub sample_start: u64,
    /// Number of annotated samples.
    pub sample_count: u64,
}

/// Metadata required to honor capture segments during selection.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordingMeta {
    /// Explicit sample rate in hertz. Selection never infers this value.
    pub sample_rate_hz: f64,
    /// Capture segments ordered by strictly increasing `sample_start`.
    pub captures: Vec<CaptureSegment>,
    /// Annotations that must lie inside the dataset.
    pub annotations: Vec<Annotation>,
}

/// One constant-frequency piece of a selected interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntervalSegment {
    /// First selected sample in this piece.
    pub sample_start: u64,
    /// Number of selected samples in this piece.
    pub sample_count: u64,
    /// Center frequency inherited from the covering capture.
    pub frequency_hz: f64,
}

/// Samples and split capture metadata for one requested interval.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectedInterval {
    /// Copied IQ samples for the requested interval.
    pub samples: Vec<Iq32>,
    /// Capture metadata split at every center-frequency change.
    pub segments: Vec<IntervalSegment>,
    /// Sample rate of the recording in hertz.
    pub sample_rate_hz: f64,
    /// Overlapping annotations clipped to the interval, in recording sample positions.
    pub annotations: Vec<Annotation>,
}

/// Errors from validating recording metadata or selecting an interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigmfError {
    /// A required field is missing, non-finite or out of range.
    InvalidParameter(&'static str),
    /// Capture `index` starts before the previous capture offset.
    DecreasingCaptureOffset { index: usize },
    /// Capture `index` repeats the previous capture offset.
    DuplicateCaptureOffset { index: usize },
    /// Annotation `index` extends past the dataset.
    AnnotationBeyondDataset { index: usize },
    /// The selection starts at `start`, before the first capture at `first`.
    SelectionBeforeFirstCapture { start: u64, first: u64 },
    /// The requested interval is not contained in the dataset.
    IntervalBeyondDataset {
        start: u64,
        count: u64,
        samples: u64,
    },
}

/// Rejects missing sample rates, unordered or repeated captures and overrun annotations.
pub fn validate_meta(meta: &RecordingMeta, sample_count: u64) -> Result<(), SigmfError> {
    if !meta.sample_rate_hz.is_finite() || meta.sample_rate_hz <= 0.0 {
        return Err(SigmfError::InvalidParameter("sample_rate"));
    }
    if meta.captures.is_empty() {
        return Err(SigmfError::InvalidParameter("captures"));
    }
    let mut previous = None;
    for (index, capture) in meta.captures.iter().enumerate() {
        if !capture.frequency_hz.is_finite() {
            return Err(SigmfError::InvalidParameter("frequency"));
        }
        if capture.sample_start > sample_count {
            return Err(SigmfError::InvalidParameter("capture_offset"));
        }
        if previous.is_some_and(|offset| capture.sample_start < offset) {
            return Err(SigmfError::DecreasingCaptureOffset { index });
        }
        if previous == Some(capture.sample_start) {
            return Err(SigmfError::DuplicateCaptureOffset { index });
        }
        previous = Some(capture.sample_start);
    }
    for (index, annotation) in meta.annotations.iter().enumerate() {
        let end = annotation
            .sample_start
            .checked_add(annotation.sample_count)
            .ok_or(SigmfError::AnnotationBeyondDataset { index })?;
        if end > sample_count {
            return Err(SigmfError::AnnotationBeyondDataset { index });
        }
    }
    Ok(())
}

/// Splits `[start, start + count)` at every capture frequency change.
pub fn split_interval(
    meta: &RecordingMeta,
    sample_count: u64,
    start: u64,
    count: u64,
) -> Result<Vec<IntervalSegment>, SigmfError> {
    validate_meta(meta, sample_count)?;
    let end = start
        .checked_add(count)
        .ok_or(SigmfError::InvalidParameter("interval"))?;
    if end > sample_count {
        return Err(SigmfError::IntervalBeyondDataset {
            start,
            count,
            samples: sample_count,
        });
    }
    let mut segments = Vec::new();
    let mut cursor = start;
    while cursor < end {
        let index = meta
            .captures
            .iter()
            .rposition(|capture| capture.sample_start <= cursor)
            .ok_or(SigmfError::SelectionBeforeFirstCapture {
                start,
                first: meta.captures[0].sample_start,
            })?;
        let next = meta
            .captures
            .get(index + 1)
            .map(|capture| capture.sample_start)
            .unwrap_or(sample_count)
            .min(end);
        if next <= cursor {
            return Err(SigmfError::InvalidParameter("capture_offset"));
        }
        segments.push(IntervalSegment {
            sample_start: cursor,
            sample_count: next - cursor,
            frequency_hz: meta.captures[index].frequency_hz,
        });
        cursor = next;
    }
    Ok(segments)
}

/// Copies the requested samples and returns their split capture metadata.
pub fn select_interval(
    meta: &RecordingMeta,
    samples: &[Iq32],
    start: u64,
    count: u64,
) -> Result<SelectedInterval, SigmfError> {
    let segments = split_interval(meta, samples.len() as u64, start, count)?;
    let begin = usize::try_from(start).map_err(|_| SigmfError::InvalidParameter("interval"))?;
    let len = usize::try_from(count).map_err(|_| SigmfError::InvalidParameter("interval"))?;
    // Neither sum overflows: validation and the split bounded both ends.
    let annotations = meta
        .annotations
        .iter()
        .filter_map(|annotation| {
            let first = annotation.sample_start.max(start);
            let end = (annotation.sample_start + annotation.sample_count).min(start + count);
            (first < end).then(|| Annotation {
                sample_start: first,
                sample_count: end - first,
            })
        })
        .collect();
    Ok(SelectedInterval {
        samples: samples[begin..begin + len].to_vec(),
        segments,
        sample_rate_hz: meta.sample_rate_hz,
        annotations,
    })
}
