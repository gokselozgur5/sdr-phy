#![forbid(unsafe_code)]

use sdr_dsp::PhyError;
use sdr_sync::carrier::CarrierLock;

fn states(lock: &mut CarrierLock, errors: &[f64]) -> Vec<bool> {
    errors.iter().map(|&error| lock.update(error)).collect()
}

#[test]
fn alternating_errors_do_not_chatter_and_sustained_excess_unlocks() -> Result<(), PhyError> {
    for sign in [1.0, -1.0] {
        let mut lock = CarrierLock::new(0.1, 0.2, 3)?;
        let entry = [0.05, 0.05, 0.05].map(|error| sign * error);
        assert_eq!(states(&mut lock, &entry), [false, false, true]);
        let alternating = [0.3, 0.15, 0.3, 0.15].map(|error| sign * error);
        assert_eq!(states(&mut lock, &alternating), [true; 4]);
        let excess = [0.3, 0.3, 0.3].map(|error| sign * error);
        assert_eq!(states(&mut lock, &excess), [true, true, false]);
        assert!(!lock.is_locked());
    }
    Ok(())
}

#[test]
fn entry_requires_consecutive_errors_within_the_entry_threshold() -> Result<(), PhyError> {
    let mut lock = CarrierLock::new(0.1, 0.2, 3)?;
    let interrupted = [0.1, 0.1, 0.15, 0.1, 0.1];
    assert_eq!(states(&mut lock, &interrupted), [false; 5]);
    assert!(lock.update(0.1));
    // The exit threshold itself is not excess error.
    assert_eq!(states(&mut lock, &[0.2; 4]), [true; 4]);
    Ok(())
}

#[test]
fn reset_clears_lock_and_dwell_counters() -> Result<(), PhyError> {
    let mut lock = CarrierLock::new(0.1, 0.2, 3)?;
    states(&mut lock, &[0.05, 0.05]);
    lock.reset();
    assert_eq!(states(&mut lock, &[0.05; 3]), [false, false, true]);
    states(&mut lock, &[0.3, 0.3]);
    lock.reset();
    assert!(!lock.is_locked());
    assert_eq!(states(&mut lock, &[0.05; 3]), [false, false, true]);
    assert_eq!(states(&mut lock, &[0.3, 0.3]), [true, true]);
    Ok(())
}

#[test]
fn nonfinite_errors_count_as_excess() -> Result<(), PhyError> {
    for error in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut lock = CarrierLock::new(0.1, 0.2, 2)?;
        assert_eq!(states(&mut lock, &[error; 3]), [false; 3]);
        states(&mut lock, &[0.0, 0.0]);
        assert_eq!(states(&mut lock, &[error; 2]), [true, false]);
    }
    Ok(())
}

#[test]
fn rejects_invalid_parameters() {
    for (enter, exit, dwell, name) in [
        (0.0, 0.2, 3, "enter"),
        (f64::NAN, 0.2, 3, "enter"),
        (0.2, 0.2, 3, "exit"),
        (0.1, f64::INFINITY, 3, "exit"),
        (0.1, 0.2, 0, "dwell"),
    ] {
        let result = CarrierLock::new(enter, exit, dwell);
        assert_eq!(result.err(), Some(PhyError::InvalidParameter(name)));
    }
}
