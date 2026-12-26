use sdr_dsp::PhyError;

/// Keeps the newest spectral rows on the CPU, overwriting the oldest when full.
pub struct Waterfall {
    capacity: usize,
    bins: usize,
    cells: Vec<f32>,
    oldest: usize,
}

impl Waterfall {
    /// Reserves room for `capacity` rows of `bins` values so pushes never allocate.
    /// Rejects a zero dimension or a size that overflows.
    pub fn new(capacity: usize, bins: usize) -> Result<Self, PhyError> {
        let cells = match capacity.checked_mul(bins) {
            Some(cells) if cells > 0 => cells,
            _ => return Err(PhyError::InvalidParameter("size")),
        };
        Ok(Self {
            capacity,
            bins,
            cells: Vec::with_capacity(cells),
            oldest: 0,
        })
    }

    /// Stores one row of exactly `bins` values.
    pub fn push(&mut self, row: &[f32]) -> Result<(), PhyError> {
        if row.len() != self.bins {
            return Err(PhyError::InvalidParameter("length"));
        }
        if self.cells.len() < self.capacity * self.bins {
            self.cells.extend_from_slice(row);
        } else {
            let start = self.oldest * self.bins;
            self.cells[start..start + self.bins].copy_from_slice(row);
            self.oldest = (self.oldest + 1) % self.capacity;
        }
        Ok(())
    }

    /// Changes the row capacity, keeping the newest rows that fit.
    /// Allocates, unlike `push`. Leaves the store unchanged on error.
    pub fn resize(&mut self, capacity: usize) -> Result<(), PhyError> {
        let mut next = Self::new(capacity, self.bins)?;
        let stale = (self.cells.len() / self.bins).saturating_sub(capacity);
        for row in self.rows().skip(stale) {
            next.cells.extend_from_slice(row);
        }
        *self = next;
        Ok(())
    }

    /// Yields the stored rows from oldest to newest.
    pub fn rows(&self) -> impl Iterator<Item = &[f32]> {
        let (newer, older) = self.cells.split_at(self.oldest * self.bins);
        older
            .chunks_exact(self.bins)
            .chain(newer.chunks_exact(self.bins))
    }
}
