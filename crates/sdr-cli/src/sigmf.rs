//! Capture-segment metadata used when selecting recorded IQ samples.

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
