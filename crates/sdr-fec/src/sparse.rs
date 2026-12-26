use sdr_dsp::PhyError;

/// A validated sparse parity-check graph held in caller-provided storage.
#[derive(Debug)]
pub struct SparseParity<'a> {
    edges: &'a [(usize, usize)],
    checks: usize,
    variables: usize,
}

impl<'a> SparseParity<'a> {
    /// Builds a graph from `(check, variable)` edges, stored in sorted order.
    ///
    /// The storage length is the edge capacity. Out-of-range indices and
    /// repeated edges are rejected. Errors leave the storage untouched.
    pub fn new(
        checks: usize,
        variables: usize,
        edges: &[(usize, usize)],
        storage: &'a mut [(usize, usize)],
    ) -> Result<Self, PhyError> {
        let (required, provided) = (edges.len(), storage.len());
        if required > provided {
            return Err(PhyError::BufferTooSmall { required, provided });
        }
        if edges.iter().any(|&(check, _)| check >= checks) {
            return Err(PhyError::InvalidParameter("check index"));
        }
        if edges.iter().any(|&(_, variable)| variable >= variables) {
            return Err(PhyError::InvalidParameter("variable index"));
        }
        // Sort a scratch copy so duplicates are found before storage changes.
        let mut sorted = Vec::new();
        sorted
            .try_reserve_exact(required)
            .map_err(|_| PhyError::InvalidParameter("graph storage"))?;
        sorted.extend_from_slice(edges);
        sorted.sort_unstable();
        if sorted.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(PhyError::InvalidParameter("duplicate edge"));
        }
        let stored = &mut storage[..required];
        stored.copy_from_slice(&sorted);
        Ok(Self {
            edges: stored,
            checks,
            variables,
        })
    }

    /// Writes one parity bit per check and returns the number of checks.
    ///
    /// `bits` holds one hard bit, zero or one, per variable. Any unused
    /// output bytes are untouched. Errors leave output untouched.
    pub fn syndrome(&self, bits: &[u8], output: &mut [u8]) -> Result<usize, PhyError> {
        if bits.len() != self.variables {
            return Err(PhyError::InvalidParameter("block length"));
        }
        if bits.iter().any(|&bit| bit > 1) {
            return Err(PhyError::InvalidParameter("hard bit value"));
        }
        let (required, provided) = (self.checks, output.len());
        let syndrome = output
            .get_mut(..required)
            .ok_or(PhyError::BufferTooSmall { required, provided })?;
        syndrome.fill(0);
        for &(check, variable) in self.edges {
            syndrome[check] ^= bits[variable];
        }
        Ok(required)
    }
}
