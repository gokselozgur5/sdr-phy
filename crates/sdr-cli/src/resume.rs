//! Resumes an interrupted Monte Carlo sweep from its completed points.

use crate::ber::{expand_sweep, measure_point, BerError, PointReport, SweepSpec};

/// Returns the full report list, measuring only the points after `completed`.
///
/// `completed` must be the leading points of the sweep described by `spec`.
/// Its values are kept as given. A report with another seed or modulation,
/// or a list longer than the sweep, is refused before any measurement.
/// So is a report that visibly contradicts the stop limits: more than
/// `max_bits` bits, or stopped with fewer bits than `max_bits` and fewer
/// errors than `max_errors`.
/// Reports carry no Eb/N0 or stop limits, so changes to the grid, and limit
/// changes that leave no trace (such as raising only `max_errors` for a point
/// that used all of `max_bits`), cannot be detected. The caller must keep the
/// grid, `max_bits` and `max_errors` unchanged between runs.
pub fn resume(spec: SweepSpec, completed: &[PointReport]) -> Result<Vec<PointReport>, BerError> {
    let points = expand_sweep(spec)?;
    if completed.len() > points.len() {
        return Err(BerError::InvalidParameter("completed"));
    }
    for report in completed {
        if report.seed != spec.seed {
            return Err(BerError::InvalidParameter("seed"));
        }
        if report.modulation != spec.modulation {
            return Err(BerError::InvalidParameter("modulation"));
        }
        let stopped = report.bits == spec.max_bits || report.errors >= spec.max_errors;
        if report.bits > spec.max_bits || !stopped {
            return Err(BerError::InvalidParameter("completed"));
        }
    }
    let mut reports = completed.to_vec();
    for &ebn0_db in &points[completed.len()..] {
        reports.push(measure_point(
            spec.seed,
            spec.modulation,
            ebn0_db,
            spec.max_bits,
            spec.max_errors,
        )?);
    }
    Ok(reports)
}
