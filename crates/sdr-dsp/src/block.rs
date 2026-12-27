#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhyError {
    BufferTooSmall { required: usize, provided: usize },
    InvalidParameter(&'static str),
    CrcMismatch { expected: u32, computed: u32 },
    UncorrectableFrame,
}

impl core::fmt::Display for PhyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::BufferTooSmall { required, provided } => write!(
                f,
                "buffer too small: required {required}, provided {provided}"
            ),
            Self::InvalidParameter(name) => write!(f, "invalid parameter: {name}"),
            Self::CrcMismatch { expected, computed } => write!(
                f,
                "CRC mismatch: expected {expected:#010x}, computed {computed:#010x}"
            ),
            Self::UncorrectableFrame => f.write_str("uncorrectable frame"),
        }
    }
}

impl std::error::Error for PhyError {}

pub trait DspBlock {
    type In: Copy;
    type Out: Copy;

    fn process(&mut self, input: &[Self::In], output: &mut [Self::Out]) -> Result<usize, PhyError>;
    fn reset(&mut self);
}
