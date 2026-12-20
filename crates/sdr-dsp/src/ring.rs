use crate::PhyError;
use core::sync::atomic::{AtomicU32, AtomicUsize};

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
}

/// Fixed-capacity FIFO of IQ samples for one producer and one consumer.
pub struct IqRing {
    slots: Box<[Slot]>,
    write: AtomicUsize,
    read: AtomicUsize,
}

impl IqRing {
    /// Reserves `capacity` slots. A capacity of zero is rejected.
    pub fn new(capacity: usize) -> Result<Self, PhyError> {
        if capacity == 0 {
            return Err(PhyError::InvalidParameter("capacity"));
        }
        Ok(Self {
            slots: (0..capacity).map(|_| Slot::new()).collect(),
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
        })
    }

    /// Returns the fixed slot count chosen at construction.
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }
}
