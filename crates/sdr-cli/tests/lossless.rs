//! Sample conservation from a byte source through `PipeReader` and `IqRing`.

use sdr_cli::pipe::{PipeFormat, PipeReader};
use sdr_dsp::{Iq32, IqRing};
use std::io::{self, Read};

/// Stored burst sample `n`, exactly representable after `Cs16Le` decoding.
fn sample(n: usize) -> Iq32 {
    let value = n as f32 / 32768.0;
    Iq32 {
        re: value,
        im: -value,
    }
}

fn encode(total: usize) -> Vec<u8> {
    (0..total as i16)
        .flat_map(|n| [n.to_le_bytes(), (-n).to_le_bytes()].concat())
        .collect()
}

/// Byte source that returns short reads, splitting records across calls.
struct Uneven<'a> {
    bytes: &'a [u8],
    calls: usize,
}

impl Read for Uneven<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let step = [1, 3, 2, 4, 1][self.calls % 5];
        self.calls += 1;
        let limit = step.min(buf.len());
        self.bytes.read(&mut buf[..limit])
    }
}

/// Offers `offers[i]` samples, then takes `takes[i]`, cycling both schedules.
fn run<R: Read>(
    source: R,
    total: usize,
    ring: &IqRing,
    offers: &[usize],
    takes: &[usize],
) -> Vec<Iq32> {
    let mut reader = PipeReader::new(source, PipeFormat::Cs16Le);
    let mut seen = Vec::new();
    let mut held = Vec::new();
    for step in 0..4 * total {
        if held.is_empty() {
            held.resize(offers[step % offers.len()], sample(0));
            let read = reader.read(&mut held).unwrap();
            held.truncate(read);
            if read == 0 {
                break;
            }
        }
        let accepted = ring.push(&held);
        held.drain(..accepted);
        let mut out = vec![sample(0); takes[step % takes.len()]];
        let taken = ring.pop(&mut out);
        seen.extend_from_slice(&out[..taken]);
    }
    let mut out = vec![sample(0); ring.capacity()];
    let taken = ring.pop(&mut out);
    seen.extend_from_slice(&out[..taken]);
    assert_eq!(first_bad(&seen, total), None, "first failing index");
    assert_eq!(reader.accepted(), total);
    assert_eq!(reader.offset(), 4 * total as u64);
    seen
}

/// First position that is missing, out of order, duplicated or surplus.
fn first_bad(seen: &[Iq32], total: usize) -> Option<usize> {
    (0..seen.len().max(total)).find(|&i| i >= total || seen.get(i) != Some(&sample(i)))
}

#[test]
fn check_reports_loss_duplication_and_surplus() {
    let burst = |ids: &[usize]| ids.iter().map(|&n| sample(n)).collect::<Vec<_>>();
    assert_eq!(first_bad(&burst(&[0, 1, 2, 3, 4, 5]), 6), None);
    assert_eq!(first_bad(&burst(&[0, 1, 2, 3, 4]), 6), Some(5));
    assert_eq!(first_bad(&burst(&[0, 1, 2, 3, 4, 3, 4, 5]), 6), Some(5));
    assert_eq!(first_bad(&burst(&[0, 1, 2, 3, 4, 5, 5]), 6), Some(6));
}

#[test]
fn refused_offer_is_delivered_exactly_once() {
    let ring = IqRing::new(4).unwrap();
    let bytes = encode(6);
    let seen = run(bytes.as_slice(), 6, &ring, &[3], &[1]);
    assert!(ring.rejected() > 0, "ring never refused input");
    assert_eq!(first_bad(&seen, 6), None, "first failing index");
    assert_eq!(ring.accepted(), 6);
}

#[test]
fn irregular_chunks_and_throttled_consumer_conserve_every_sample() {
    const TOTAL: usize = 1000;
    let ring = IqRing::new(7).unwrap();
    let bytes = encode(TOTAL);
    let source = Uneven {
        bytes: &bytes,
        calls: 0,
    };
    let seen = run(source, TOTAL, &ring, &[3, 11, 1, 5, 2], &[1, 4, 0, 2]);
    assert!(ring.rejected() > 0, "ring never refused input");
    assert_eq!(first_bad(&seen, TOTAL), None, "first failing index");
    assert_eq!(seen.len(), TOTAL);
    assert_eq!(ring.accepted(), TOTAL);
}
