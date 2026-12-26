/// Keeps the newest spectral rows on the CPU, overwriting the oldest when full.
pub struct Waterfall {
    capacity: usize,
    bins: usize,
    cells: Vec<f32>,
    oldest: usize,
}

impl Waterfall {
    /// Reserves room for `capacity` rows of `bins` values so pushes never allocate.
    /// Both must be nonzero.
    pub fn new(capacity: usize, bins: usize) -> Self {
        Self {
            capacity,
            bins,
            cells: Vec::with_capacity(capacity * bins),
            oldest: 0,
        }
    }

    /// Stores one row of exactly `bins` values.
    pub fn push(&mut self, row: &[f32]) {
        if self.cells.len() < self.capacity * self.bins {
            self.cells.extend_from_slice(row);
        } else {
            let start = self.oldest * self.bins;
            self.cells[start..start + self.bins].copy_from_slice(row);
            self.oldest = (self.oldest + 1) % self.capacity;
        }
    }

    /// Yields the stored rows from oldest to newest.
    pub fn rows(&self) -> impl Iterator<Item = &[f32]> {
        let (newer, older) = self.cells.split_at(self.oldest * self.bins);
        older
            .chunks_exact(self.bins)
            .chain(newer.chunks_exact(self.bins))
    }
}
