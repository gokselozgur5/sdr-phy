//! Normalize recorded integer IQ components with explicit endianness.

/// Integer IQ encodings supported by recorded captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IqSampleFormat {
    /// Unsigned eight-bit offset-binary in-phase then quadrature.
    Cu8,
    /// Signed sixteen-bit in-phase then quadrature.
    Cs16,
}

/// Byte order of multi-byte integer components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteOrder {
    /// Least significant byte first.
    Little,
    /// Most significant byte first.
    Big,
    /// Host order. Rejected because it is not portable.
    Native,
}

/// Errors from normalizing recorded integer IQ components.
#[derive(Debug)]
pub enum FormatError {
    /// The caller output cannot hold the decoded sample count.
    BufferTooSmall { required: usize, provided: usize },
    /// A constructor argument is outside the supported range.
    InvalidParameter(&'static str),
    /// Decoding requires an explicit little or big endian order.
    AmbiguousByteOrder,
    /// The stream ended with a partial complex pair at `offset`.
    IncompletePair { offset: u64 },
}
