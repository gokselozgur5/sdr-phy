use crate::{Iq32, IqRing, PhyError};

/// Live producer reservation over a contiguous logical span of an `IqRing`.
pub struct IqGrant<'a> {
    ring: &'a IqRing,
    write_pos: usize,
    len: usize,
    spent: bool,
}

#[allow(clippy::len_without_is_empty)]
impl IqGrant<'_> {
    /// Returns the reserved span length chosen at `grant`.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Writes one sample at a logical offset in `0..len()`.
    ///
    /// The sample stays invisible to `pop` until a successful `commit`.
    pub fn write(&mut self, offset: usize, sample: Iq32) -> Result<(), PhyError> {
        if self.spent {
            return Err(PhyError::InvalidParameter("grant"));
        }
        if offset >= self.len {
            return Err(PhyError::InvalidParameter("grant offset"));
        }
        self.ring.store_reserved(self.write_pos, offset, sample);
        Ok(())
    }

    /// Writes `samples` at logical offsets `0..samples.len()`.
    ///
    /// `samples.len()` must be `<= len()`. On error, no slot is changed.
    pub fn write_samples(&mut self, samples: &[Iq32]) -> Result<(), PhyError> {
        if self.spent {
            return Err(PhyError::InvalidParameter("grant"));
        }
        if samples.len() > self.len {
            return Err(PhyError::InvalidParameter("write length"));
        }
        for (offset, &sample) in samples.iter().enumerate() {
            self.ring.store_reserved(self.write_pos, offset, sample);
        }
        Ok(())
    }

    /// Publishes the first `count` reserved samples.
    ///
    /// `count` must be `<= len()`. A shorter count is a partial commit.
    /// Reserved slots after `count` are abandoned and stay invisible.
    /// On success the grant is spent. On error the reservation stays live.
    pub fn commit(&mut self, count: usize) -> Result<(), PhyError> {
        if self.spent {
            return Err(PhyError::InvalidParameter("grant"));
        }
        if count > self.len {
            return Err(PhyError::InvalidParameter("commit length"));
        }
        self.ring.publish_prefix(count);
        self.spent = true;
        self.ring.set_grant_live(false);
        Ok(())
    }
}

impl Drop for IqGrant<'_> {
    fn drop(&mut self) {
        if !self.spent {
            self.ring.set_grant_live(false);
        }
    }
}

impl IqRing {
    /// Reserves `count` unpublished slots for indexed writes.
    ///
    /// `count` must be in `1..=capacity`. The free slot count must be at
    /// least `count`. Only one grant may be live. A successful grant does
    /// not publish samples.
    ///
    /// When fewer than `count` slots are free, `rejected` grows by `count`.
    /// The other errors leave it unchanged.
    ///
    /// A leaked guard, for example through `mem::forget`, stays live: `push`
    /// and `grant` accept nothing until `clear_grant` is called.
    pub fn grant(&self, count: usize) -> Result<IqGrant<'_>, PhyError> {
        if self.grant_is_live() {
            return Err(PhyError::InvalidParameter("grant"));
        }
        if count == 0 || count > self.capacity() {
            return Err(PhyError::InvalidParameter("grant length"));
        }
        let free = self.published_free();
        if free < count {
            self.note_flow(0, count);
            return Err(PhyError::BufferTooSmall {
                required: count,
                provided: free,
            });
        }
        self.set_grant_live(true);
        Ok(IqGrant {
            ring: self,
            write_pos: self.current_write_pos(),
            len: count,
            spent: false,
        })
    }

    /// Releases the reservation of a leaked grant.
    ///
    /// The exclusive borrow proves that no `IqGrant` is alive. A leaked
    /// grant has published nothing, so its writes stay invisible.
    pub fn clear_grant(&mut self) {
        self.set_grant_live(false);
    }
}
