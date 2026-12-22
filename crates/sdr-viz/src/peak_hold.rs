use std::time::Duration;

use sdr_dsp::PhyError;

use crate::DISPLAY_FLOOR_DB;

/// Holds one decaying peak in dB per native FFT bin.
pub struct PeakHold {
    decay_db_per_second: f64,
    peaks: Vec<f64>,
}

impl PeakHold {
    /// Sets the positive, finite decay rate in dB per recording second.
    pub fn new(decay_db_per_second: f64) -> Result<Self, PhyError> {
        if !decay_db_per_second.is_finite() || decay_db_per_second <= 0.0 {
            return Err(PhyError::InvalidParameter("decay_db_per_second"));
        }
        Ok(Self {
            decay_db_per_second,
            peaks: Vec::new(),
        })
    }

    /// Updates from a nonempty, finite spectrum and returns peaks in input order.
    /// Supply the recording time since the last successful update.
    /// The first row and any change in bin count start a new hold.
    pub fn update(
        &mut self,
        row: &[f32],
        elapsed: Duration,
    ) -> Result<impl Iterator<Item = f32> + '_, PhyError> {
        if row.is_empty() || row.iter().any(|power| !power.is_finite()) {
            return Err(PhyError::InvalidParameter("row"));
        }
        let floor = f64::from(DISPLAY_FLOOR_DB);
        if self.peaks.len() != row.len() {
            self.peaks.clear();
            self.peaks.resize(row.len(), floor);
        }
        let decay = self.decay_db_per_second * elapsed.as_secs_f64();
        for (peak, power) in self.peaks.iter_mut().zip(row) {
            *peak = (*peak - decay).max(f64::from(*power)).max(floor);
        }
        Ok(self.peaks.iter().map(|&peak| peak as f32))
    }
}
