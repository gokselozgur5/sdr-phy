use sdr_cli::pipe::{PipeError, PipeFormat, PipeReader, StopReason};
use sdr_dsp::Iq32;
use std::io::Cursor;

fn cu8_records(pairs: &[(u8, u8)]) -> Vec<u8> {
    pairs.iter().flat_map(|&(i, q)| [i, q]).collect()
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
