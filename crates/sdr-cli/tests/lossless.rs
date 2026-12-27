//! Sample conservation from a byte source through `PipeReader` and `IqRing`.

use sdr_dsp::Iq32;

/// Stored burst sample `n`, exactly representable after `Cs16Le` decoding.
fn sample(n: usize) -> Iq32 {
    let value = n as f32 / 32768.0;
    Iq32 {
        re: value,
        im: -value,
    }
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
