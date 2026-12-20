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
    /// Capture segments ordered by nondecreasing `sample_start`.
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
}

/// Errors from validating recording metadata or selecting an interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigmfError {
    /// A required field is missing, non-finite or out of range.
    InvalidParameter(&'static str),
    /// Capture `index` starts before the previous capture offset.
    DecreasingCaptureOffset { index: usize },
    /// Annotation `index` extends past the dataset.
    AnnotationBeyondDataset { index: usize },
    /// The requested interval is not contained in the dataset.
    IntervalBeyondDataset {
        start: u64,
        count: u64,
        samples: u64,
    },
}

/// Rejects missing sample rates, decreasing captures and overrun annotations.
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
