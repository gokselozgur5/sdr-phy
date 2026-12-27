use sdr_cli::pipe::{PipeError, PipeFormat, PipeReader, StopReason};
use sdr_dsp::Iq32;
use std::io::{self, Cursor, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

fn cu8_records(pairs: &[(u8, u8)]) -> Vec<u8> {
    pairs.iter().flat_map(|&(i, q)| [i, q]).collect()
}

/// Fills every buffer and fails after 64 calls, like a source that never ends.
struct Endless {
    calls: usize,
}

impl Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.calls += 1;
        if self.calls > 64 {
            return Err(io::Error::other("read budget exhausted"));
        }
        buf.fill(0);
        Ok(buf.len())
    }
}

#[test]
fn close_after_a_limit_does_not_drain_the_source() {
    let mut reader = PipeReader::new(Endless { calls: 0 }, PipeFormat::Cu8);
    reader.stop_after(1);
    let mut slot = [Iq32::default(); 1];
    assert_eq!(reader.read(&mut slot).expect("first record"), 1);
    assert_eq!(
        reader.close().expect("close reads nothing"),
        StopReason::RecordLimit { accepted: 1 }
    );
    assert_eq!(reader.offset(), 2);
}

#[test]
fn close_after_cancel_does_not_drain_the_source() {
    let mut reader = PipeReader::new(Endless { calls: 0 }, PipeFormat::Cu8);
    let mut slot = [Iq32::default(); 1];
    assert_eq!(reader.read(&mut slot).expect("first record"), 1);
    reader.cancel();
    assert_eq!(
        reader.close().expect("close reads nothing"),
        StopReason::Cancelled { accepted: 1 }
    );
    assert_eq!(reader.offset(), 2);
}

#[test]
fn stops_after_exact_accepted_records_under_backpressure() {
    let bytes = cu8_records(&[(0, 0), (255, 255), (0, 255), (255, 0), (127, 128)]);
    let mut reader = PipeReader::new(Cursor::new(bytes), PipeFormat::Cu8);
    reader.stop_after(3);

    let mut accepted = Vec::new();
    let mut slot = [Iq32::default(); 1];
    loop {
        match reader.read(&mut slot) {
            Ok(0) => break,
            Ok(1) => accepted.push(slot[0]),
            other => panic!("expected one accepted record, got {other:?}"),
        }
    }

    assert_eq!(accepted.len(), 3);
    assert_eq!(reader.accepted(), 3);
    assert_eq!(reader.offset(), 6);
    assert_eq!(accepted[0], Iq32 { re: -1.0, im: -1.0 });
    assert_eq!(accepted[1], Iq32 { re: 1.0, im: 1.0 });
    assert_eq!(accepted[2], Iq32 { re: -1.0, im: 1.0 });
    assert_eq!(reader.read(&mut slot).expect("stopped"), 0);
}

#[test]
fn distinguishes_cancel_from_truncated_recording_and_releases_once() {
    let mut truncated = PipeReader::new(Cursor::new(vec![0, 255, 128]), PipeFormat::Cu8);
    let mut output = [Iq32::default(); 2];
    assert_eq!(truncated.read(&mut output[..1]).expect("complete pair"), 1);
    match truncated.read(&mut output[1..]) {
        Err(PipeError::TruncatedRecord {
            offset: 2,
            pending: 1,
        }) => {}
        other => panic!("expected truncated recording, got {other:?}"),
    }

    let mut cancelled = PipeReader::new(Cursor::new(vec![0, 255, 255, 0, 1]), PipeFormat::Cu8);
    assert_eq!(cancelled.read(&mut output[..1]).expect("first record"), 1);
    cancelled.cancel();
    assert_eq!(cancelled.read(&mut output).expect("cancelled read"), 0);
    cancelled.drain().expect("finite source");
    assert_eq!(
        cancelled.close().expect("first close"),
        StopReason::Cancelled { accepted: 1 }
    );
    assert_eq!(
        cancelled.close().expect("second close"),
        StopReason::Cancelled { accepted: 1 }
    );
    assert_eq!(cancelled.offset(), 5);
}

/// Raises the flag from inside a source call, as another thread could.
struct RaisesFlag(Arc<OnceLock<Arc<AtomicBool>>>);

impl Read for RaisesFlag {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(flag) = self.0.get() {
            flag.store(true, Ordering::SeqCst);
        }
        buf.fill(0);
        Ok(buf.len())
    }
}

#[test]
fn a_set_cancel_flag_makes_the_next_read_return_zero() {
    let mut reader = PipeReader::new(Endless { calls: 0 }, PipeFormat::Cu8);
    reader.cancel_flag().store(true, Ordering::SeqCst);
    let mut output = [Iq32::default(); 2];
    assert_eq!(reader.read(&mut output).expect("flagged read"), 0);
    assert_eq!(
        reader.close().expect("close reads nothing"),
        StopReason::Cancelled { accepted: 0 }
    );
    assert_eq!(reader.offset(), 0);
}

#[test]
fn a_flag_set_during_a_read_keeps_the_records_already_written() {
    let slot = Arc::new(OnceLock::new());
    let mut reader = PipeReader::new(RaisesFlag(slot.clone()), PipeFormat::Cu8);
    slot.set(reader.cancel_flag()).expect("empty slot");
    let mut output = [Iq32::default(); 4];
    assert_eq!(reader.read(&mut output).expect("interrupted read"), 1);
    assert_eq!(
        reader.close().expect("close reads nothing"),
        StopReason::Cancelled { accepted: 1 }
    );
    assert_eq!(reader.offset(), 2);
}

/// Yields one byte, then one interrupted call, then the rest of two records.
struct FailsOnce {
    calls: usize,
    rest: Cursor<[u8; 3]>,
}

impl Read for FailsOnce {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.calls += 1;
        match self.calls {
            1 => (&[0u8][..]).read(buf),
            2 => Err(io::ErrorKind::Interrupted.into()),
            _ => self.rest.read(buf),
        }
    }
}

#[test]
fn a_failed_drain_never_yields_misaligned_samples() {
    let source = FailsOnce {
        calls: 0,
        rest: Cursor::new([255, 0, 255]),
    };
    let mut reader = PipeReader::new(source, PipeFormat::Cu8);
    match reader.drain() {
        Err(PipeError::Io(error)) => assert_eq!(error.kind(), io::ErrorKind::Interrupted),
        other => panic!("expected the interrupted error, got {other:?}"),
    }
    let mut output = [Iq32::default(); 4];
    assert_eq!(reader.read(&mut output).expect("read after drain"), 0);
    reader.drain().expect("second drain");
    assert_eq!(reader.offset(), 4);
    assert_eq!(
        reader.close().expect("close"),
        StopReason::EndOfStream { accepted: 0 }
    );
}

#[test]
fn close_finishes_a_failed_drain() {
    let source = FailsOnce {
        calls: 0,
        rest: Cursor::new([255, 0, 255]),
    };
    let mut reader = PipeReader::new(source, PipeFormat::Cu8);
    match reader.drain() {
        Err(PipeError::Io(error)) => assert_eq!(error.kind(), io::ErrorKind::Interrupted),
        other => panic!("expected the interrupted error, got {other:?}"),
    }
    assert_eq!(
        reader.close().expect("close finishes the raw drain"),
        StopReason::EndOfStream { accepted: 0 }
    );
    assert_eq!(reader.offset(), 4);
}

fn five_records(limit: usize) -> PipeReader<Cursor<[u8; 10]>> {
    let mut reader = PipeReader::new(Cursor::new([0; 10]), PipeFormat::Cu8);
    reader.stop_after(limit);
    reader
}

#[test]
fn limit_is_reported_as_the_stop_reason() {
    for limit in [2, 5] {
        let mut reader = five_records(limit);
        let mut output = [Iq32::default(); 8];
        assert_eq!(reader.read(&mut output).expect("up to the limit"), limit);
        for _ in 0..2 {
            assert_eq!(
                reader.close().expect("close"),
                StopReason::RecordLimit { accepted: limit }
            );
        }
    }
}

#[test]
fn close_reports_a_truncation_once_then_stores_the_reason() {
    // `read_first` leaves the error either deferred by `read` or unseen.
    for read_first in [false, true] {
        let mut reader = PipeReader::new(Cursor::new([0, 255, 128]), PipeFormat::Cu8);
        if read_first {
            let mut output = [Iq32::default(); 4];
            assert_eq!(reader.read(&mut output).expect("complete pair"), 1);
        }
        assert!(matches!(
            reader.close(),
            Err(PipeError::TruncatedRecord {
                offset: 2,
                pending: 1
            })
        ));
        assert_eq!(
            reader.close().expect("stored reason"),
            StopReason::Truncated {
                accepted: usize::from(read_first)
            }
        );
    }
}

#[test]
fn close_stores_a_truncated_header_as_truncated() {
    let mut reader = PipeReader::rtl_tcp(Cursor::new(*b"RTL0"));
    assert!(matches!(
        reader.close(),
        Err(PipeError::TruncatedHeader { pending: 4 })
    ));
    assert_eq!(
        reader.close().expect("stored reason"),
        StopReason::Truncated { accepted: 0 }
    );
}

#[test]
fn close_after_a_drain_reports_a_cut_source() {
    let mut reader = PipeReader::new(Cursor::new([0, 1, 2]), PipeFormat::Cu8);
    let mut output = [Iq32::default(); 4];
    assert_eq!(reader.read(&mut output).expect("complete pair"), 1);
    assert!(matches!(
        reader.drain(),
        Err(PipeError::TruncatedRecord {
            offset: 2,
            pending: 1
        })
    ));
    reader.drain().expect("second drain");
    assert_eq!(
        reader.close().expect("close"),
        StopReason::Truncated { accepted: 1 }
    );

    let mut reader = PipeReader::new(Cursor::new([0; 6]), PipeFormat::Cs16Le);
    reader.drain().expect("drain");
    assert_eq!(
        reader.close().expect("close"),
        StopReason::Truncated { accepted: 0 }
    );
}

#[test]
fn close_after_a_drain_counts_the_rtl_tcp_header() {
    let cut = StopReason::Truncated { accepted: 0 };
    let whole = StopReason::EndOfStream { accepted: 0 };
    for (len, expected) in [(4, cut), (15, cut), (16, whole)] {
        let mut bytes = vec![0; len];
        bytes[..4].copy_from_slice(b"RTL0");
        let mut reader = PipeReader::rtl_tcp(Cursor::new(bytes));
        reader.drain().expect("drain");
        assert_eq!(reader.close().expect("close"), expected, "{len} bytes");
    }
}
