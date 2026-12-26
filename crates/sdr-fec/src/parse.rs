use crate::frame::{
    fill_to, frame_len, require_capacity, validate_crc, ByteCursor, HEADER_LEN, TRAILER_LEN,
};
use sdr_dsp::PhyError;

/// Incrementally decodes frames produced by [`crate::encode_frame`].
///
/// The parser uses caller-provided storage for one encoded frame.
pub struct FrameParser<'a> {
    workspace: &'a mut [u8],
    filled: usize,
    header_rejections: u64,
    checksum_rejections: u64,
}

impl<'a> FrameParser<'a> {
    /// Creates a parser with space for at most `workspace.len() - 8` payload bytes,
    /// capped at `u16::MAX`. Returns `BufferTooSmall` if fewer than eight bytes are available.
    pub fn new(workspace: &'a mut [u8]) -> Result<Self, PhyError> {
        require_capacity(HEADER_LEN + TRAILER_LEN, workspace.len())?;
        let filled = 0;
        Ok(Self {
            workspace,
            filled,
            header_rejections: 0,
            checksum_rejections: 0,
        })
    }

    /// Headers rejected for a wrong complement or a length beyond the workspace.
    pub fn header_rejections(&self) -> u64 {
        self.header_rejections
    }

    /// Complete frames rejected for a checksum mismatch.
    pub fn checksum_rejections(&self) -> u64 {
        self.checksum_rejections
    }

    /// Discards a partial frame or a verified frame awaiting output.
    ///
    /// Rejection counts cover the parser's lifetime and are kept.
    pub fn reset(&mut self) {
        self.filled = 0;
    }

    /// Consumes a prefix of input and reports its length on every outcome.
    ///
    /// Returns `Ok(None)` when more input is needed and `Ok(Some(n))` after
    /// writing one verified payload of `n` bytes. Any output suffix is untouched.
    /// Errors and incomplete frames leave all output bytes untouched.
    ///
    /// A short output retains the verified frame. Retry with a larger output
    /// and the unconsumed input suffix, or with empty input to drain the frame.
    /// The retry consumes zero input bytes.
    ///
    /// On a malformed or oversized header, the parser consumes through the
    /// header. On a checksum error, it consumes through the trailer. Both
    /// errors reset the parser. Resume at the next known frame boundary when
    /// the rejected bytes do not provide reliable framing.
    pub fn feed(
        &mut self,
        input: &[u8],
        output: &mut [u8],
    ) -> (usize, Result<Option<usize>, PhyError>) {
        let (consumed, _, result) = self.feed_with_visits(input, output);
        (consumed, result)
    }

    /// Feeds input and returns consumed length, examined bytes, and the result.
    pub fn feed_with_visits(
        &mut self,
        input: &[u8],
        output: &mut [u8],
    ) -> (usize, usize, Result<Option<usize>, PhyError>) {
        let mut cursor = ByteCursor::new(input);
        let result = self.parse(&mut cursor, output);
        (cursor.consumed(), cursor.examined(), result)
    }

    fn parse(
        &mut self,
        input: &mut ByteCursor<'_>,
        output: &mut [u8],
    ) -> Result<Option<usize>, PhyError> {
        if self.filled < HEADER_LEN
            && !fill_to(&mut self.workspace[..HEADER_LEN], &mut self.filled, input)
        {
            return Ok(None);
        }
        let end = frame_len(self.workspace, self.workspace.len()).inspect_err(|_| {
            self.filled = 0;
            self.header_rejections = self.header_rejections.saturating_add(1);
        })?;
        // A full frame retained from a previous call already passed its CRC.
        if self.filled < end {
            if !fill_to(&mut self.workspace[..end], &mut self.filled, input) {
                return Ok(None);
            }
            validate_crc(&self.workspace[..end]).inspect_err(|_| {
                self.filled = 0;
                self.checksum_rejections = self.checksum_rejections.saturating_add(1);
            })?;
        }
        let payload = &self.workspace[HEADER_LEN..end - TRAILER_LEN];
        require_capacity(payload.len(), output.len())?;
        output[..payload.len()].copy_from_slice(payload);
        self.filled = 0;
        Ok(Some(payload.len()))
    }
}
