#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhyError {
    BufferTooSmall { required: usize, provided: usize },
    InvalidParameter(&'static str),
    CrcMismatch { expected: u32, computed: u32 },
    UncorrectableFrame,
}

pub trait DspBlock {
    type In: Copy;
    type Out: Copy;

    fn process(&mut self, input: &[Self::In], output: &mut [Self::Out]) -> Result<usize, PhyError>;
    fn reset(&mut self);
}
