//! Allocation-free OFDM cyclic prefix framing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrefixError {
    InvalidLengths,
    IncompleteBlock,
    ShortOutput,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CyclicPrefix {
    useful: usize,
    framed: usize,
}

impl CyclicPrefix {
    pub fn new(useful: usize, prefix: usize) -> Result<Self, PrefixError> {
        if useful == 0 || prefix > useful {
            return Err(PrefixError::InvalidLengths);
        }
        let framed = useful
            .checked_add(prefix)
            .ok_or(PrefixError::InvalidLengths)?;
        Ok(Self { useful, framed })
    }

    /// Frame one complete symbol. On error the output remains unchanged.
    pub fn insert<T: Copy>(&self, input: &[T], output: &mut [T]) -> Result<usize, PrefixError> {
        if input.len() != self.useful {
            return Err(PrefixError::IncompleteBlock);
        }
        if output.len() < self.framed {
            return Err(PrefixError::ShortOutput);
        }
        let prefix = self.framed - self.useful;
        output[..prefix].copy_from_slice(&input[self.useful - prefix..]);
        output[prefix..self.framed].copy_from_slice(input);
        Ok(self.framed)
    }
}
