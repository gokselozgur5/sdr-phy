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
