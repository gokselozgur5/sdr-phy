//! Allocation gate for the steady state and reset paths of the channel blocks.

#![forbid(unsafe_code)]

use allocation_counter::measure;
use std::hint::black_box;

#[test]
fn counter_detects_allocation() {
    let _ = measure(|| {});
    let control = measure(|| {
        let samples = vec![black_box(1.0_f32); 128];
        black_box(samples.as_slice());
        drop(samples);
    });

    assert!(control.count_total > 0, "{control:?}");
}
