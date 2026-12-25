//! Allocation-free OFDM cyclic prefix framing.

#![forbid(unsafe_code)]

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

    /// Frame complete symbols. On error the output remains unchanged.
    pub fn insert<T: Copy>(&self, input: &[T], output: &mut [T]) -> Result<usize, PrefixError> {
        let len = output_len(input.len(), output.len(), self.useful, self.framed)?;
        let prefix = self.framed - self.useful;
        for (symbol, block) in input
            .chunks_exact(self.useful)
            .zip(output[..len].chunks_exact_mut(self.framed))
        {
            block[..prefix].copy_from_slice(&symbol[self.useful - prefix..]);
            block[prefix..].copy_from_slice(symbol);
        }
        Ok(len)
    }

    /// Recover complete symbols. On error the output remains unchanged.
    pub fn remove<T: Copy>(&self, input: &[T], output: &mut [T]) -> Result<usize, PrefixError> {
        let len = output_len(input.len(), output.len(), self.framed, self.useful)?;
        let prefix = self.framed - self.useful;
        for (block, symbol) in input
            .chunks_exact(self.framed)
            .zip(output[..len].chunks_exact_mut(self.useful))
        {
            symbol.copy_from_slice(&block[prefix..]);
        }
        Ok(len)
    }
}

fn output_len(input: usize, capacity: usize, from: usize, to: usize) -> Result<usize, PrefixError> {
    if !input.is_multiple_of(from) {
        return Err(PrefixError::IncompleteBlock);
    }
    let blocks = input / from;
    if blocks > capacity / to {
        return Err(PrefixError::ShortOutput);
    }
    Ok(blocks * to)
}
