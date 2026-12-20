/// Maximum sentences in one stored AIS fragment group.
pub const AIS_MAX_SENTENCES: u8 = 9;
/// Maximum Table C.1 armor characters in one stored fragment.
pub const AIS_MAX_FRAGMENT_ARMOR: usize = 62;
/// Maximum concatenated armor characters in one assembled group.
pub const AIS_MAX_ASSEMBLED_ARMOR: usize = 168;
/// Maximum assembled AIS payload length in bytes.
pub const AIS_MAX_PAYLOAD_BYTES: usize = 126;
/// Incomplete fragment groups held by one reassembler.
pub const AIS_GROUP_CAPACITY: usize = 30;
/// Logical tick age after which an incomplete group expires.
pub const AIS_FRAGMENT_TTL: u64 = 32;

/// AIS radio channel stored with a fragment, when the caller recorded one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AisChannel {
    A,
    B,
}

/// One stored multipart AIS observation after sentence fields are split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AisFragment {
    pub total: u8,
    pub number: u8,
    pub sequential_id: Option<u8>,
    pub channel: Option<AisChannel>,
    pub fill_bits: u8,
    pub armor: [u8; AIS_MAX_FRAGMENT_ARMOR],
    pub armor_len: u8,
    pub tick: u64,
}

#[derive(Clone, Copy)]
struct StoredPart {
    armor: [u8; AIS_MAX_FRAGMENT_ARMOR],
    armor_len: u8,
    fill_bits: u8,
}

#[derive(Clone, Copy)]
struct GroupSlot {
    occupied: bool,
    total: u8,
    last_tick: u64,
    parts: [Option<StoredPart>; AIS_MAX_SENTENCES as usize],
}

impl GroupSlot {
    const EMPTY: Self = Self {
        occupied: false,
        total: 0,
        last_tick: 0,
        parts: [None; AIS_MAX_SENTENCES as usize],
    };
}

/// Bounded reassembler for stored multipart AIS fragments.
pub struct AisReassembler {
    groups: [GroupSlot; AIS_GROUP_CAPACITY],
    pending: [u8; AIS_MAX_PAYLOAD_BYTES],
    pending_len: Option<usize>,
}

impl Default for AisReassembler {
    fn default() -> Self {
        Self::new()
    }
}

impl AisReassembler {
    /// Starts with no incomplete groups and no pending payload.
    pub fn new() -> Self {
        Self {
            groups: [GroupSlot::EMPTY; AIS_GROUP_CAPACITY],
            pending: [0; AIS_MAX_PAYLOAD_BYTES],
            pending_len: None,
        }
    }

    /// Drops every incomplete group and any pending payload.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Returns the number of incomplete groups, `0..=30`.
    pub fn pending_groups(&self) -> usize {
        self.groups.iter().filter(|slot| slot.occupied).count()
    }
}
