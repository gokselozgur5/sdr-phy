use crate::{IqRing, PhyError};

/// Live producer reservation over a contiguous logical span of an `IqRing`.
pub struct IqGrant<'a> {
    ring: &'a IqRing,
    len: usize,
    spent: bool,
}

impl IqGrant<'_> {
    /// Returns the reserved span length chosen at `grant`.
    pub fn len(&self) -> usize {
        self.len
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
    pub fn grant(&self, count: usize) -> Result<IqGrant<'_>, PhyError> {
        if self.grant_is_live() {
            return Err(PhyError::InvalidParameter("grant"));
        }
        if count == 0 || count > self.capacity() {
            return Err(PhyError::InvalidParameter("grant length"));
        }
        let free = self.published_free();
        if free < count {
            return Err(PhyError::BufferTooSmall {
                required: count,
                provided: free,
            });
        }
        self.set_grant_live(true);
        Ok(IqGrant {
            ring: self,
            len: count,
            spent: false,
        })
    }
}
