//! Resumes an interrupted Monte Carlo sweep from its completed points.

use crate::ber::{expand_sweep, measure_point, BerError, PointReport, SweepSpec};

/// Returns the full report list, measuring only the points after `completed`.
///
/// `completed` must be the leading points of the sweep described by `spec`.
/// Its values are kept as given. A report with another seed or modulation,
/// or a list longer than the sweep, is refused before any measurement.
/// Reports carry no Eb/N0 or stop limits, so the caller must keep the grid,
/// `max_bits` and `max_errors` unchanged between runs.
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
