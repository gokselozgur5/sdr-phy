use crate::{Iq32, PhyError};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

struct Slot {
    re: AtomicU32,
    im: AtomicU32,
}

impl Slot {
    const fn new() -> Self {
        Self {
            re: AtomicU32::new(0),
            im: AtomicU32::new(0),
        }
    }

    fn store(&self, sample: Iq32) {
        self.re.store(sample.re.to_bits(), Ordering::Relaxed);
        self.im.store(sample.im.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> Iq32 {
        Iq32 {
            re: f32::from_bits(self.re.load(Ordering::Relaxed)),
            im: f32::from_bits(self.im.load(Ordering::Relaxed)),
        }
    }
}

fn published_len(write: usize, read: usize, capacity: usize) -> usize {
    write.wrapping_sub(read).min(capacity)
}

/// Fixed-capacity FIFO of IQ samples for one producer and one consumer.
pub struct IqRing {
    slots: Box<[Slot]>,
    write: AtomicUsize,
    read: AtomicUsize,
    write_pos: AtomicUsize,
    read_pos: AtomicUsize,
    grant_live: AtomicBool,
    high_water: AtomicUsize,
    accepted: AtomicUsize,
    rejected: AtomicUsize,
}

impl IqRing {
    /// Largest accepted slot count, 2 GiB of samples.
    pub const MAX_CAPACITY: usize = 1 << 28;

    /// Reserves `capacity` slots. A capacity of zero, above
    /// [`Self::MAX_CAPACITY`], or one that cannot be allocated, is rejected.
    pub fn new(capacity: usize) -> Result<Self, PhyError> {
        if capacity == 0 || capacity > Self::MAX_CAPACITY {
            return Err(PhyError::InvalidParameter("capacity"));
        }
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(capacity)
            .map_err(|_| PhyError::InvalidParameter("capacity"))?;
        slots.resize_with(capacity, Slot::new);
        Ok(Self {
            slots: slots.into_boxed_slice(),
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            write_pos: AtomicUsize::new(0),
            read_pos: AtomicUsize::new(0),
            grant_live: AtomicBool::new(false),
            high_water: AtomicUsize::new(0),
            accepted: AtomicUsize::new(0),
            rejected: AtomicUsize::new(0),
        })
    }

    /// Returns the fixed slot count chosen at construction.
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Returns the published sample count.
    ///
    /// Unpublished grant writes are excluded. The value is in `0..=capacity`.
    /// It is exact when neither side moves during the call. During transfer,
    /// a thread other than the producer and the consumer gets an upper
    /// estimate that can exceed the real count, so one high reading is not
    /// proof of a full ring. `high_water` is not affected, because only the
    /// producer updates it.
    pub fn occupancy(&self) -> usize {
        // `read` goes first: the consumer releases it only after seeing `write`,
        // so the later `write` load cannot be behind it.
        let read = self.read.load(Ordering::Acquire);
        let write = self.write.load(Ordering::Acquire);
        published_len(write, read, self.capacity())
    }

    /// Returns the peak published occupancy observed since construction.
    pub fn high_water(&self) -> usize {
        self.high_water.load(Ordering::Relaxed)
    }

    fn note_high_water(&self) {
        self.high_water
            .fetch_max(self.occupancy(), Ordering::Relaxed);
    }

    /// Returns the cumulative count of samples accepted by the producer.
    pub fn accepted(&self) -> usize {
        self.accepted.load(Ordering::Relaxed)
    }

    /// Returns the cumulative count of samples rejected by the producer.
    pub fn rejected(&self) -> usize {
        self.rejected.load(Ordering::Relaxed)
    }

    pub(crate) fn note_flow(&self, accepted: usize, offered: usize) {
        self.accepted.fetch_add(accepted, Ordering::Relaxed);
        self.rejected
            .fetch_add(offered.saturating_sub(accepted), Ordering::Relaxed);
    }

    /// Seeds wrapping counters so tests can cross `usize` overflow.
    #[doc(hidden)]
    pub fn seed_counters(&self, write: usize, read: usize) {
        self.write.store(write, Ordering::Relaxed);
        self.read.store(read, Ordering::Relaxed);
    }

    /// Writes as many leading samples as free slots allow.
    ///
    /// A full ring accepts none. Unread samples are never overwritten.
    /// Returns the accepted count.
    pub fn push(&self, samples: &[Iq32]) -> usize {
        if self.grant_live.load(Ordering::Relaxed) {
            self.note_flow(0, samples.len());
            return 0;
        }
        let read = self.read.load(Ordering::Acquire);
        let write = self.write.load(Ordering::Relaxed);
        let write_pos = self.write_pos.load(Ordering::Relaxed);
        let free = self.capacity() - write.wrapping_sub(read);
        let accepted = samples.len().min(free);
        let capacity = self.capacity();
        for (offset, &sample) in samples[..accepted].iter().enumerate() {
            let index = (write_pos + offset) % capacity;
            self.slots[index].store(sample);
        }
        self.write_pos
            .store((write_pos + accepted) % capacity, Ordering::Relaxed);
        self.write
            .store(write.wrapping_add(accepted), Ordering::Release);
        self.note_high_water();
        self.note_flow(accepted, samples.len());
        accepted
    }

    /// Reads up to `output.len()` samples in FIFO order.
    ///
    /// An empty ring writes none. A short buffer leaves unread samples queued.
    /// Unwritten output slots stay unchanged. Returns the written count.
    pub fn pop(&self, output: &mut [Iq32]) -> usize {
        let write = self.write.load(Ordering::Acquire);
        let read = self.read.load(Ordering::Relaxed);
        let read_pos = self.read_pos.load(Ordering::Relaxed);
        let available = write.wrapping_sub(read);
        let taken = output.len().min(available);
        let capacity = self.capacity();
        for (offset, slot) in output[..taken].iter_mut().enumerate() {
            let index = (read_pos + offset) % capacity;
            *slot = self.slots[index].load();
        }
        self.read_pos
            .store((read_pos + taken) % capacity, Ordering::Relaxed);
        self.read.store(read.wrapping_add(taken), Ordering::Release);
        taken
    }

    pub(crate) fn grant_is_live(&self) -> bool {
        self.grant_live.load(Ordering::Relaxed)
    }

    pub(crate) fn set_grant_live(&self, live: bool) {
        self.grant_live.store(live, Ordering::Relaxed);
    }

    pub(crate) fn published_free(&self) -> usize {
        let read = self.read.load(Ordering::Acquire);
        let write = self.write.load(Ordering::Relaxed);
        self.capacity() - write.wrapping_sub(read)
    }

    pub(crate) fn current_write_pos(&self) -> usize {
        self.write_pos.load(Ordering::Relaxed)
    }

    pub(crate) fn store_reserved(&self, write_pos: usize, offset: usize, sample: Iq32) {
        let index = (write_pos + offset) % self.capacity();
        self.slots[index].store(sample);
    }

    pub(crate) fn publish_prefix(&self, count: usize) {
        let write_pos = self.write_pos.load(Ordering::Relaxed);
        let write = self.write.load(Ordering::Relaxed);
        self.write_pos
            .store((write_pos + count) % self.capacity(), Ordering::Relaxed);
        self.write
            .store(write.wrapping_add(count), Ordering::Release);
        self.note_high_water();
        self.note_flow(count, count);
    }
}

#[cfg(test)]
mod tests {
    use super::published_len;

    #[test]
    fn occupancy_is_clamped() {
        assert_eq!(published_len(8, 0, 4), 4);
        assert_eq!(published_len(2, usize::MAX - 1, 8), 4);
    }
}
