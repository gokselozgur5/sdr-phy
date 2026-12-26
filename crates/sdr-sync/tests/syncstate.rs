//! Shared contract of the synchronization loops: chunking and reset.

use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::carrier::CarrierLock;
use sdr_sync::gardner::GardnerTiming;
use sdr_sync::mueller::MuellerMullerTiming;

/// Two samples per symbol, alternating +1, +1, -1, -1.
fn square_wave() -> [Iq32; 8] {
    std::array::from_fn(|index| Iq32 {
        re: if index % 4 < 2 { 1.0 } else { -1.0 },
        im: 0.0,
    })
}

/// A fixed trace with a timing and carrier offset, so the loops keep moving.
fn trace() -> [Iq32; 33] {
    std::array::from_fn(|index| {
        let (sin, cos) = (0.3 + 0.05 * index as f32).sin_cos();
        let pulse = ((index as f32 - 1.3) * std::f32::consts::FRAC_PI_2).cos();
        Iq32 {
            re: pulse * cos,
            im: pulse * sin,
        }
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
fn gardner_timing_is_unchanged_by_any_cut() {
    let input = trace();
    let new = || GardnerTiming::new(0.125, 0.1).unwrap();
    let whole = gardner_run(&mut new(), &input);
    assert!(!whole.0.is_empty());

    for cut in 0..=input.len() {
        let mut timing = new();
        let mut parts = gardner_run(&mut timing, &input[..cut]).0;
        let (rest, error, phase) = gardner_run(&mut timing, &input[cut..]);
        parts.extend(rest);
        assert_eq!((parts, error, phase), whole, "cut {cut}");
    }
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

#[test]
fn gardner_timing_replays_after_a_reset_at_any_point() {
    let input = square_wave();
    let new = || GardnerTiming::new(0.0, 0.1).unwrap();
    let fresh = gardner_run(&mut new(), &input);

    for cut in 0..=input.len() {
        let mut reused = new();
        gardner_run(&mut reused, &input[..cut]);
        reused.reset();
        assert_eq!(gardner_run(&mut reused, &input), fresh, "reset after {cut}");
    }
}

/// Each sample of the fixed trace paired with its quadrant decision.
fn observations() -> [(Iq32, Iq32); 33] {
    trace().map(|sample| {
        let decision = Iq32 {
            re: sample.re.signum(),
            im: sample.im.signum(),
        };
        (sample, decision)
    })
}

/// Advances and phase bits of one run, then the timing error bits.
fn mueller_run(
    timing: &mut MuellerMullerTiming,
    input: &[(Iq32, Iq32)],
) -> (Vec<(usize, u64)>, u64) {
    let mut output = vec![(0, 0.0); input.len()];
    let count = timing.process(input, &mut output).unwrap();
    let positions = output[..count]
        .iter()
        .map(|&(advance, phase)| (advance, phase.to_bits()))
        .collect();
    (positions, timing.timing_error().to_bits())
}

#[test]
fn mueller_muller_timing_is_unchanged_by_any_cut() {
    let input = observations();
    let new = || MuellerMullerTiming::centered_acquisition(0.1, 0.01).unwrap();
    let whole = mueller_run(&mut new(), &input);
    assert_eq!(whole.0.len(), input.len());

    for cut in 0..=input.len() {
        let mut timing = new();
        let mut parts = mueller_run(&mut timing, &input[..cut]).0;
        let (rest, error) = mueller_run(&mut timing, &input[cut..]);
        parts.extend(rest);
        // An empty second part leaves the error of the first part in place.
        assert_eq!((parts, error), whole, "cut {cut}");
    }
}

#[test]
fn mueller_muller_timing_replays_like_a_new_instance_after_reset() {
    let input = observations();
    let new = || MuellerMullerTiming::centered_acquisition(0.1, 0.01).unwrap();
    let fresh = mueller_run(&mut new(), &input);

    let mut reused = new();
    mueller_run(&mut reused, &input);
    assert_ne!(reused.timing_error(), 0.0);
    reused.reset();

    assert_eq!(reused.timing_error(), 0.0);
    assert_eq!(reused.fractional_phase(), new().fractional_phase());
    assert_eq!(mueller_run(&mut reused, &input), fresh);
}

fn lock_detector() -> CarrierLock {
    CarrierLock::new(0.1, 0.5, 3).unwrap()
}

fn lock_run(lock: &mut CarrierLock, errors: &[f64]) -> Vec<bool> {
    errors.iter().map(|&error| lock.update(error)).collect()
}

#[test]
fn carrier_lock_is_unchanged_by_any_cut() {
    // Acquires, loses and reacquires lock, with interrupted dwells.
    let errors = [
        0.0, 0.0, 0.3, 0.0, 0.0, 0.0, 0.3, 0.9, 0.9, 0.0, 0.9, 0.9, 0.9, 0.0, 0.0, 0.0,
    ];
    let whole = lock_run(&mut lock_detector(), &errors);
    assert!(whole.windows(2).any(|pair| pair == [true, false]));

    for cut in 0..=errors.len() {
        let mut lock = lock_detector();
        let mut parts = lock_run(&mut lock, &errors[..cut]);
        parts.extend(lock_run(&mut lock, &errors[cut..]));
        assert_eq!(parts, whole, "cut {cut}");
    }
}

#[test]
fn carrier_lock_needs_the_full_dwell_again_after_reset() {
    let mut lock = lock_detector();
    assert_eq!(lock_run(&mut lock, &[0.0; 3]), [false, false, true]);
    lock.reset();
    assert!(!lock.is_locked());
    assert_eq!(lock_run(&mut lock, &[0.0; 3]), [false, false, true]);

    // A partial dwell is cleared too.
    lock.reset();
    lock_run(&mut lock, &[0.0; 2]);
    lock.reset();
    assert_eq!(lock_run(&mut lock, &[0.0; 3]), [false, false, true]);
}
