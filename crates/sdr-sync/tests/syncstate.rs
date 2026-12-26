//! Shared contract of the synchronization loops: chunking and reset.

use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::gardner::GardnerTiming;

/// Two samples per symbol, alternating +1, +1, -1, -1.
fn square_wave() -> [Iq32; 8] {
    std::array::from_fn(|index| Iq32 {
        re: if index % 4 < 2 { 1.0 } else { -1.0 },
        im: 0.0,
    })
}

fn bits(symbols: &[Iq32]) -> Vec<(u32, u32)> {
    symbols
        .iter()
        .map(|symbol| (symbol.re.to_bits(), symbol.im.to_bits()))
        .collect()
}

/// Output bits, timing error bits and fractional phase bits of one run.
fn gardner_run(timing: &mut GardnerTiming, input: &[Iq32]) -> (Vec<(u32, u32)>, u64, u64) {
    let mut output = vec![Iq32::default(); input.len()];
    let count = timing.process(input, &mut output).unwrap();
    (
        bits(&output[..count]),
        timing.timing_error().to_bits(),
        timing.fractional_phase().to_bits(),
    )
}

#[test]
fn gardner_timing_replays_like_a_new_instance_after_reset() {
    let new = || GardnerTiming::new(0.0, 0.1).unwrap();
    let fresh = gardner_run(&mut new(), &square_wave());

    let mut reused = new();
    gardner_run(&mut reused, &square_wave());
    // The first run must leave state behind for the reset to clear.
    assert_ne!(reused.timing_error(), 0.0);
    reused.reset();

    assert_eq!(reused.timing_error(), 0.0);
    assert_eq!(gardner_run(&mut reused, &square_wave()), fresh);
}
