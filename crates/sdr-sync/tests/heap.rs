use allocation_counter::measure;
use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::preamble::{PreambleDetector, PreamblePeak};
use std::hint::black_box;

const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };

/// Runs `call` once to warm up, then requires the next run to leave the heap alone.
fn steady<T>(block: &str, mut call: impl FnMut() -> T) -> T {
    black_box(call());
    let mut result = None;
    let heap = measure(|| result = Some(black_box(call())));
    assert_eq!((heap.count_total, heap.count_current), (0, 0), "{block}");
    result.expect("measured call ran")
}

fn preamble() {
    let mut detector = PreambleDetector::new(&[ONE; 8], 0.5).unwrap();
    let (quiet, loud) = ([Iq32::default(); 32], [ONE; 32]);
    let mut peaks = [PreamblePeak {
        start: 0,
        score: 0.0,
    }];
    let mut inputs = [&quiet, &loud].into_iter();
    let written = steady("PreambleDetector::process", || {
        let input = inputs.next().unwrap();
        detector.process(black_box(input), &mut peaks)
    });
    assert_eq!(written, Ok(1));
}

#[test]
fn steady_state_sync_uses_no_heap() {
    let _ = measure(|| {});
    let control = measure(|| {
        let mut fresh = black_box(Vec::new());
        fresh.push(black_box(ONE));
        black_box(fresh);
    });
    assert_ne!(control.count_total, 0, "the counter must see a fresh Vec");
    preamble();
}
