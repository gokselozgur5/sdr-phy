//! Local IQ byte-stream reader with cancellation and drain.
//!
//! Closing after a cancel or a reached record limit reads nothing more.
//! Call `drain` to consume the rest of a finite source.

use sdr_dsp::Iq32;
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Offset-binary center used by unsigned RTL-SDR captures.
const CU8_CENTER: f32 = 127.5;
/// Size of the greeting that `rtl_tcp` sends before the first sample.
const RTL_TCP_HEADER_LEN: usize = 12;

/// Interleaved sample layout of a local IQ byte stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipeFormat {
    /// Unsigned eight-bit in-phase then quadrature bytes.
    Cu8,
    /// Signed sixteen-bit little-endian in-phase then quadrature.
    Cs16Le,
}

impl PipeFormat {
    fn record_len(self) -> usize {
        match self {
            Self::Cu8 => 2,
            Self::Cs16Le => 4,
        }
    }
}

/// Errors from reading or stopping a local IQ pipe.
#[derive(Debug)]
pub enum PipeError {
    /// The underlying byte source failed.
    Io(io::Error),
    /// A constructor argument is outside the supported range.
    InvalidParameter(&'static str),
    /// The source ended inside a sample at `offset` with `pending` bytes.
    TruncatedRecord { offset: u64, pending: usize },
    /// The source ended after only `pending` bytes of the stream header.
    TruncatedHeader { pending: usize },
    /// The stream header does not start with the `rtl_tcp` magic.
    BadMagic([u8; 4]),
}

impl From<io::Error> for PipeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Outcome of releasing a local IQ reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// The caller cancelled after `accepted` full records.
    Cancelled { accepted: usize },
    /// The source ended on a record boundary after `accepted` records.
    EndOfStream { accepted: usize },
    /// The record limit was reached after `accepted` records and the rest was
    /// left unread.
    RecordLimit { accepted: usize },
    /// The source ended inside a record or the stream header after `accepted`
    /// records.
    Truncated { accepted: usize },
}

fn decode_cu8(component: u8) -> f32 {
    (f32::from(component) - CU8_CENTER) / CU8_CENTER
}

fn decode_record(format: PipeFormat, bytes: &[u8]) -> Iq32 {
    match format {
        PipeFormat::Cu8 => Iq32 {
            re: decode_cu8(bytes[0]),
            im: decode_cu8(bytes[1]),
        },
        PipeFormat::Cs16Le => {
            let re = i16::from_le_bytes([bytes[0], bytes[1]]);
            let im = i16::from_le_bytes([bytes[2], bytes[3]]);
            Iq32 {
                re: f32::from(re) / 32768.0,
                im: f32::from(im) / 32768.0,
            }
        }
    }
}

/// Reads complete IQ records from a local byte source.
#[derive(Debug)]
pub struct PipeReader<R> {
    source: R,
    format: PipeFormat,
    framed: bool,
    /// Stream header bytes that precede the first record.
    prefix: u64,
    header: [u8; RTL_TCP_HEADER_LEN],
    header_len: usize,
    pending: [u8; 4],
    pending_len: usize,
    accepted: usize,
    limit: Option<usize>,
    offset: u64,
    eof: bool,
    draining: bool,
    cancelled: bool,
    cancel_flag: Arc<AtomicBool>,
    closed: Option<StopReason>,
    deferred: Option<PipeError>,
}

impl<R: Read> PipeReader<R> {
    /// Wraps `source` and decodes records in `format`.
    pub fn new(source: R, format: PipeFormat) -> Self {
        Self {
            source,
            format,
            framed: false,
            prefix: 0,
            header: [0; RTL_TCP_HEADER_LEN],
            header_len: 0,
            pending: [0; 4],
            pending_len: 0,
            accepted: 0,
            limit: None,
            offset: 0,
            eof: false,
            draining: false,
            cancelled: false,
            cancel_flag: Arc::default(),
            closed: None,
            deferred: None,
        }
    }

    /// Wraps an `rtl_tcp` byte stream: the header, then unsigned eight-bit records.
    pub fn rtl_tcp(source: R) -> Self {
        let mut reader = Self::new(source, PipeFormat::Cu8);
        reader.framed = true;
        reader.prefix = RTL_TCP_HEADER_LEN as u64;
        reader
    }

    /// Returns the number of full records written to a caller buffer.
    pub fn accepted(&self) -> usize {
        self.accepted
    }

    /// Returns the byte offset of the next unread source byte.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Stops after `records` accepted full records, including later reads.
    pub fn stop_after(&mut self, records: usize) {
        self.limit = Some(records);
    }

    /// Requests a graceful stop. Later reads return zero records.
    pub fn cancel(&mut self) {
        if self.closed.is_none() {
            self.cancelled = true;
        }
    }

    /// Returns a shared flag that requests the same stop as `cancel`.
    ///
    /// Another thread can set it while `read` runs. `read` checks it between
    /// records, so it does not interrupt a blocked source call.
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel_flag)
    }

    fn latch_cancel_flag(&mut self) {
        if self.cancel_flag.load(Ordering::SeqCst) {
            self.cancel();
        }
    }

    /// Writes complete records into `output`. A short slice is backpressure.
    ///
    /// An `Err` means that this call wrote no record. A source failure after
    /// at least one record returns `Ok` with the count, and the next `read`
    /// or `close` returns the error. A source I/O error is returned once;
    /// a truncated record is returned by every later `read` until `close`
    /// reports it.
    ///
    /// `Ok(0)` for an empty `output` slice is not an end state.
    pub fn read(&mut self, output: &mut [Iq32]) -> Result<usize, PipeError> {
        self.latch_cancel_flag();
        if self.cancelled || self.draining || self.closed.is_some() {
            return Ok(0);
        }
        if let Some(error) = self.deferred.take() {
            return Err(error);
        }
        let mut written = 0;
        while written < output.len() {
            self.latch_cancel_flag();
            if self.cancelled || self.limit.is_some_and(|limit| self.accepted >= limit) {
                break;
            }
            match self.next_record() {
                Ok(Some(sample)) => {
                    output[written] = sample;
                    written += 1;
                    self.accepted += 1;
                }
                Ok(None) => break,
                Err(error) if written == 0 => return Err(error),
                Err(error) => {
                    self.deferred = Some(error);
                    break;
                }
            }
        }
        Ok(written)
    }

    fn skip_header(&mut self) -> Result<(), PipeError> {
        while self.framed && self.header_len < RTL_TCP_HEADER_LEN {
            if !self.eof {
                let n = self.source.read(&mut self.header[self.header_len..])?;
                self.eof = n == 0;
                self.header_len += n;
                self.offset += n as u64;
            }
            if self.eof {
                return Err(PipeError::TruncatedHeader {
                    pending: self.header_len,
                });
            }
        }
        if self.framed {
            let [a, b, c, d, ..] = self.header;
            if [a, b, c, d] != *b"RTL0" {
                return Err(PipeError::BadMagic([a, b, c, d]));
            }
            self.framed = false;
        }
        Ok(())
    }

    fn next_record(&mut self) -> Result<Option<Iq32>, PipeError> {
        self.skip_header()?;
        let need = self.format.record_len();
        while self.pending_len < need {
            if self.eof {
                return self.finish_partial();
            }
            let n = self
                .source
                .read(&mut self.pending[self.pending_len..need])?;
            if n == 0 {
                self.eof = true;
                return self.finish_partial();
            }
            self.pending_len += n;
            self.offset += n as u64;
        }
        let sample = decode_record(self.format, &self.pending[..need]);
        self.pending_len = 0;
        Ok(Some(sample))
    }

    fn finish_partial(&self) -> Result<Option<Iq32>, PipeError> {
        if self.pending_len == 0 {
            Ok(None)
        } else {
            Err(PipeError::TruncatedRecord {
                offset: self.offset - self.pending_len as u64,
                pending: self.pending_len,
            })
        }
    }

    /// Releases pending state once and reports why the reader stopped.
    ///
    /// After a cancel or a reached record limit nothing is read from the
    /// source. Otherwise the remaining records are read to the end of stream.
    /// An error still owed by `read` is returned first. A truncation error is
    /// returned once and later calls return `Truncated`; other errors store no
    /// reason.
    ///
    /// After `drain` has started, a source that ends inside a record or the
    /// stream header gives `Ok(Truncated)`, because the caller asked for the
    /// bytes to be discarded.
    pub fn close(&mut self) -> Result<StopReason, PipeError> {
        if let Some(reason) = self.closed {
            return Ok(reason);
        }
        self.latch_cancel_flag();
        if let Some(error) = self.deferred.take() {
            return Err(self.record_truncation(error));
        }
        let reason = if self.cancelled {
            StopReason::Cancelled {
                accepted: self.accepted,
            }
        } else if self.limit.is_some_and(|limit| self.accepted >= limit) {
            StopReason::RecordLimit {
                accepted: self.accepted,
            }
        } else {
            let cut = if self.draining {
                self.drain()?;
                self.ended_inside_record()
            } else {
                self.drain_records()
                    .map_err(|error| self.record_truncation(error))?;
                false
            };
            let accepted = self.accepted;
            if cut {
                StopReason::Truncated { accepted }
            } else {
                StopReason::EndOfStream { accepted }
            }
        };
        self.pending_len = 0;
        self.closed = Some(reason);
        Ok(reason)
    }

    /// Tells whether the consumed bytes stop inside the header or a record.
    fn ended_inside_record(&self) -> bool {
        self.offset < self.prefix
            || !(self.offset - self.prefix).is_multiple_of(self.format.record_len() as u64)
    }

    /// Makes a truncation the final stop reason and hands the error back.
    fn record_truncation(&mut self, error: PipeError) -> PipeError {
        if matches!(
            error,
            PipeError::TruncatedRecord { .. } | PipeError::TruncatedHeader { .. }
        ) {
            self.pending_len = 0;
            self.closed = Some(StopReason::Truncated {
                accepted: self.accepted,
            });
        }
        error
    }

    /// Discards source bytes until the source returns zero.
    ///
    /// This ignores a cancel or a record limit, and does not return for a
    /// source that never ends. An error still owed by `read` is returned
    /// first, with nothing drained. Once draining has started, later reads
    /// return zero records, and a failed drain can be called again.
    ///
    /// A source cut inside a record still drains with `Ok`; `close` then
    /// reports `Truncated`.
    pub fn drain(&mut self) -> Result<(), PipeError> {
        if let Some(error) = self.deferred.take() {
            return Err(error);
        }
        self.draining = true;
        self.pending_len = 0;
        self.framed = false;
        let mut buf = [0u8; 32];
        while !self.eof {
            let n = self.source.read(&mut buf)?;
            self.offset += n as u64;
            self.eof = n == 0;
        }
        Ok(())
    }

    fn drain_records(&mut self) -> Result<(), PipeError> {
        while self.next_record()?.is_some() {}
        Ok(())
    }
}

impl<R> Drop for PipeReader<R> {
    fn drop(&mut self) {
        self.pending_len = 0;
    }
}
