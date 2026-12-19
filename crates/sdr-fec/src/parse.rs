use crate::frame::{fill_to, frame_len, require_capacity, validate_crc, HEADER_LEN, TRAILER_LEN};
use sdr_dsp::PhyError;

type FeedResult = (usize, Result<Option<usize>, PhyError>);

pub struct FrameParser<'a> {
    workspace: &'a mut [u8],
    filled: usize,
}

impl<'a> FrameParser<'a> {
    pub fn new(workspace: &'a mut [u8]) -> Result<Self, PhyError> {
        require_capacity(HEADER_LEN + TRAILER_LEN, workspace.len())?;
        let filled = 0;
        Ok(Self { workspace, filled })
    }

    pub fn feed(&mut self, mut input: &[u8], output: &mut [u8]) -> FeedResult {
        let supplied = input.len();
        let result = self.parse(&mut input, output);
        (supplied - input.len(), result)
    }

    fn parse(&mut self, input: &mut &[u8], output: &mut [u8]) -> Result<Option<usize>, PhyError> {
        if self.filled < HEADER_LEN
            && !fill_to(&mut self.workspace[..HEADER_LEN], &mut self.filled, input)
        {
            return Ok(None);
        }
        let end =
            frame_len(self.workspace, self.workspace.len()).inspect_err(|_| self.filled = 0)?;
        if self.filled < end {
            if !fill_to(&mut self.workspace[..end], &mut self.filled, input) {
                return Ok(None);
            }
            validate_crc(&self.workspace[..end]).inspect_err(|_| self.filled = 0)?;
        }
        let payload = &self.workspace[HEADER_LEN..end - TRAILER_LEN];
        require_capacity(payload.len(), output.len())?;
        output[..payload.len()].copy_from_slice(payload);
        self.filled = 0;
        Ok(Some(payload.len()))
    }
}
