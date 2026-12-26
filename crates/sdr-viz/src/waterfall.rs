use sdr_dsp::PhyError;

/// Keeps the newest spectral rows on the CPU, overwriting the oldest when full.
pub struct Waterfall {
    capacity: usize,
    bins: usize,
    cells: Vec<f32>,
    oldest: usize,
    pending: usize,
    /// Newest rows never yet handed to an upload, a subset of the pending ones.
    unseen: usize,
    dropped: u64,
}

impl Waterfall {
    /// Reserves room for `capacity` rows of `bins` values so pushes never allocate.
    /// Rejects a zero dimension or a size that overflows or cannot be reserved.
    pub fn new(capacity: usize, bins: usize) -> Result<Self, PhyError> {
        let cells = match capacity.checked_mul(bins) {
            Some(cells) if cells > 0 => cells,
            _ => return Err(PhyError::InvalidParameter("size")),
        };
        let mut storage = Vec::new();
        storage
            .try_reserve_exact(cells)
            .map_err(|_| PhyError::InvalidParameter("size"))?;
        Ok(Self {
            capacity,
            bins,
            cells: storage,
            oldest: 0,
            pending: 0,
            unseen: 0,
            dropped: 0,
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
        self.pending = (self.pending + 1).min(self.capacity);
        if self.unseen < self.capacity {
            self.unseen += 1;
        } else {
            self.dropped += 1;
        }
        Ok(())
    }

    /// Hands over rows not yet uploaded, oldest first, as `(texture_row, values)`.
    /// The texture is `bins` wide and `capacity` high. Every yielded row counts as
    /// uploaded once this is called, so apply them all.
    pub fn take_uploads(&mut self) -> impl Iterator<Item = (usize, &[f32])> {
        let len = self.cells.len() / self.bins;
        let first = len - std::mem::take(&mut self.pending);
        self.unseen = 0;
        let (cells, oldest, bins) = (&self.cells, self.oldest, self.bins);
        (first..len).map(move |age| {
            let slot = (oldest + age) % len;
            (slot, &cells[slot * bins..][..bins])
        })
    }

    /// Values per row, which is the texture width.
    pub fn bins(&self) -> usize {
        self.bins
    }

    /// Rows kept, which is the texture height.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Rows that hold data. Texture slots `0..len()` are the only valid ones;
    /// the rest were never written or are left over from before a shrink.
    pub fn len(&self) -> usize {
        self.cells.len() / self.bins
    }

    /// Whether no row holds data yet.
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// Texture row holding the oldest value, where drawing starts.
    pub fn oldest_texture_row(&self) -> usize {
        self.oldest
    }

    /// Rows overwritten before they were ever handed to an upload.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Changes the row capacity, keeping the newest rows that fit.
    /// The texture must be recreated, so every kept row is pending again.
    /// Allocates, unlike `push`. Leaves the store unchanged on error.
    pub fn resize(&mut self, capacity: usize) -> Result<(), PhyError> {
        let mut next = Self::new(capacity, self.bins)?;
        let stale = (self.cells.len() / self.bins).saturating_sub(capacity);
        for row in self.rows().skip(stale) {
            next.cells.extend_from_slice(row);
        }
        next.pending = next.cells.len() / next.bins;
        // Only rows that were never handed over count as lost.
        next.unseen = self.unseen.min(capacity);
        next.dropped = self.dropped + self.unseen.saturating_sub(capacity) as u64;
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
