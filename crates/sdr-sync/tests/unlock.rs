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
