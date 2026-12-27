use sdr_dsp::PhyError;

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
    payload_bits: Option<usize>,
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
            payload_bits: None,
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

    /// Bit length, before octet padding, of the payload `push` last completed.
    ///
    /// Covers a written or pending payload. `None` before any and after `reset`.
    pub fn payload_bits(&self) -> Option<usize> {
        self.payload_bits
    }

    /// Writes a completed payload that did not fit a previous output buffer.
    pub fn take_pending(&mut self, output: &mut [u8]) -> Result<Option<usize>, PhyError> {
        let Some(len) = self.pending_len else {
            return Ok(None);
        };
        if output.len() < len {
            return Err(PhyError::BufferTooSmall {
                required: len,
                provided: output.len(),
            });
        }
        output[..len].copy_from_slice(&self.pending[..len]);
        self.pending_len = None;
        Ok(Some(len))
    }

    fn emit(
        &mut self,
        buffer: &[u8],
        bits: usize,
        output: &mut [u8],
    ) -> Result<Option<usize>, PhyError> {
        let packed = &buffer[..bits.div_ceil(8)];
        self.payload_bits = Some(bits);
        if output.len() < packed.len() {
            self.pending[..packed.len()].copy_from_slice(packed);
            self.pending_len = Some(packed.len());
            return Err(PhyError::BufferTooSmall {
                required: packed.len(),
                provided: output.len(),
            });
        }
        output[..packed.len()].copy_from_slice(packed);
        Ok(Some(packed.len()))
    }

    /// Accepts one stored fragment and writes assembled payload bytes when complete.
    ///
    /// A part whose total differs from its group, or that differs from the stored
    /// part of the same number, drops the group and starts a new one. So does a part whose tick is more than
    /// `AIS_FRAGMENT_TTL` after the last stored part of the group.
    ///
    /// While a completed payload is pending, returns `InvalidParameter("payload pending")`
    /// and ignores `fragment`; read the payload with `take_pending` and push again.
    pub fn push(
        &mut self,
        fragment: &AisFragment,
        output: &mut [u8],
    ) -> Result<Option<usize>, PhyError> {
        if self.pending_len.is_some() {
            return Err(PhyError::InvalidParameter("payload pending"));
        }
        check_fragment(fragment)?;
        if fragment.total == 1 {
            let mut packed = [0u8; AIS_MAX_PAYLOAD_BYTES];
            let armor = &fragment.armor[..usize::from(fragment.armor_len)];
            let bits = pack_armor(armor, fragment.fill_bits, &mut packed)?;
            return self.emit(&packed, bits, output);
        }
        self.store_multipart(fragment, output)
    }

    /// Drops incomplete groups older than `AIS_FRAGMENT_TTL` ticks.
    pub fn expire(&mut self, now: u64) -> usize {
        let mut dropped = 0usize;
        for slot in &mut self.groups {
            if slot.occupied && now.saturating_sub(slot.last_tick) > AIS_FRAGMENT_TTL {
                *slot = GroupSlot::EMPTY;
                dropped += 1;
            }
        }
        dropped
    }

    fn store_multipart(
        &mut self,
        fragment: &AisFragment,
        output: &mut [u8],
    ) -> Result<Option<usize>, PhyError> {
        let index = group_index(fragment);
        let part_index = usize::from(fragment.number - 1);
        let slot = &mut self.groups[index];
        if slot.occupied && fragment.tick.saturating_sub(slot.last_tick) > AIS_FRAGMENT_TTL {
            *slot = GroupSlot::EMPTY;
        }
        let contradicts = slot.total != fragment.total
            || slot.parts[part_index].is_some_and(|stored| !same_part(&stored, fragment));
        if slot.occupied && contradicts {
            *slot = GroupSlot::EMPTY;
        }
        if !slot.occupied {
            store_part(slot, fragment);
            slot.occupied = true;
            slot.total = fragment.total;
            slot.last_tick = fragment.tick;
            return Ok(None);
        }
        if slot.parts[part_index].is_some() {
            return Ok(None);
        }
        store_part(slot, fragment);
        slot.last_tick = fragment.tick;
        let complete = slot.parts[..usize::from(slot.total)]
            .iter()
            .all(Option::is_some);
        if complete {
            self.assemble_group(index, output)
        } else {
            Ok(None)
        }
    }

    fn assemble_group(
        &mut self,
        index: usize,
        output: &mut [u8],
    ) -> Result<Option<usize>, PhyError> {
        let slot = self.groups[index];
        let mut armor = [0u8; AIS_MAX_ASSEMBLED_ARMOR];
        let mut armor_len = 0usize;
        for number in 0..slot.total {
            let Some(part) = slot.parts[usize::from(number)] else {
                self.groups[index] = GroupSlot::EMPTY;
                return Err(PhyError::InvalidParameter("assembled length"));
            };
            let len = usize::from(part.armor_len);
            if armor_len.saturating_add(len) > AIS_MAX_ASSEMBLED_ARMOR {
                self.groups[index] = GroupSlot::EMPTY;
                return Err(PhyError::InvalidParameter("assembled length"));
            }
            armor[armor_len..armor_len + len].copy_from_slice(&part.armor[..len]);
            armor_len += len;
        }
        if armor_len == 0 {
            self.groups[index] = GroupSlot::EMPTY;
            return Err(PhyError::InvalidParameter("assembled length"));
        }
        let fill_bits = slot.parts[usize::from(slot.total - 1)]
            .map(|part| part.fill_bits)
            .unwrap_or(0);
        let mut packed = [0u8; AIS_MAX_PAYLOAD_BYTES];
        match pack_armor(&armor[..armor_len], fill_bits, &mut packed) {
            Ok(bits) => {
                self.groups[index] = GroupSlot::EMPTY;
                self.emit(&packed, bits, output)
            }
            Err(err) => {
                self.groups[index] = GroupSlot::EMPTY;
                Err(err)
            }
        }
    }
}

fn channel_bucket(channel: Option<AisChannel>) -> usize {
    match channel {
        None => 0,
        Some(AisChannel::A) => 1,
        Some(AisChannel::B) => 2,
    }
}

fn group_index(fragment: &AisFragment) -> usize {
    let sequential_id = fragment.sequential_id.unwrap_or(0);
    channel_bucket(fragment.channel) * 10 + usize::from(sequential_id)
}

fn store_part(slot: &mut GroupSlot, fragment: &AisFragment) {
    let mut armor = [0u8; AIS_MAX_FRAGMENT_ARMOR];
    let len = usize::from(fragment.armor_len);
    armor[..len].copy_from_slice(&fragment.armor[..len]);
    slot.parts[usize::from(fragment.number - 1)] = Some(StoredPart {
        armor,
        armor_len: fragment.armor_len,
        fill_bits: fragment.fill_bits,
    });
}

fn same_part(stored: &StoredPart, fragment: &AisFragment) -> bool {
    stored.armor_len == fragment.armor_len
        && stored.fill_bits == fragment.fill_bits
        && stored.armor[..usize::from(stored.armor_len)]
            == fragment.armor[..usize::from(fragment.armor_len)]
}

fn armor_legal(byte: u8) -> bool {
    (0x30..=0x57).contains(&byte) || (0x60..=0x77).contains(&byte)
}

fn check_fragment(fragment: &AisFragment) -> Result<(), PhyError> {
    if !(1..=AIS_MAX_SENTENCES).contains(&fragment.total) {
        return Err(PhyError::InvalidParameter("fragment total"));
    }
    if fragment.number < 1 || fragment.number > fragment.total {
        return Err(PhyError::InvalidParameter("fragment number"));
    }
    if fragment.fill_bits > 5 {
        return Err(PhyError::InvalidParameter("fill bits"));
    }
    if fragment.number < fragment.total && fragment.fill_bits != 0 {
        return Err(PhyError::InvalidParameter("fill bits"));
    }
    if fragment.armor_len == 0 || usize::from(fragment.armor_len) > AIS_MAX_FRAGMENT_ARMOR {
        return Err(PhyError::InvalidParameter("armor length"));
    }
    let armor = &fragment.armor[..usize::from(fragment.armor_len)];
    if armor.iter().any(|&byte| !armor_legal(byte)) {
        return Err(PhyError::InvalidParameter("armor"));
    }
    match (fragment.total, fragment.sequential_id) {
        (2..=AIS_MAX_SENTENCES, None) => Err(PhyError::InvalidParameter("sequential id")),
        (_, Some(id)) if id > 9 => Err(PhyError::InvalidParameter("sequential id")),
        _ => Ok(()),
    }
}

fn armor_value(byte: u8) -> u8 {
    let mut value = byte - 48;
    if value > 40 {
        value -= 8;
    }
    value
}

fn pack_armor(armor: &[u8], fill_bits: u8, output: &mut [u8]) -> Result<usize, PhyError> {
    let bit_count = armor.len().saturating_mul(6);
    let fill = usize::from(fill_bits);
    if bit_count == 0 || fill > bit_count {
        return Err(PhyError::InvalidParameter("assembled length"));
    }
    let remaining = bit_count - fill;
    if remaining == 0 || remaining > 1008 {
        return Err(PhyError::InvalidParameter("assembled length"));
    }
    let byte_len = remaining.div_ceil(8);
    if byte_len == 0 || byte_len > AIS_MAX_PAYLOAD_BYTES {
        return Err(PhyError::InvalidParameter("assembled length"));
    }
    output[..byte_len].fill(0);
    for (index, &ch) in armor.iter().enumerate() {
        let value = armor_value(ch);
        for bit in 0..6 {
            let stream = index * 6 + bit;
            if stream >= remaining {
                break;
            }
            let shifted = 5 - bit;
            output[stream / 8] |= ((value >> shifted) & 1) << (stream % 8);
        }
    }
    Ok(remaining)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AisObservation;

    #[test]
    fn fill_bits_count_against_a_pending_report() {
        let mut armor = [0; AIS_MAX_FRAGMENT_ARMOR];
        armor[..28].copy_from_slice(b"15RTgt0PAso;90TKcjM8h6g208CQ");
        let fragment = AisFragment {
            total: 1,
            number: 1,
            sequential_id: None,
            channel: None,
            fill_bits: 5,
            armor,
            armor_len: 28,
            tick: 0,
        };
        let mut reassembler = AisReassembler::new();
        assert_eq!(reassembler.payload_bits(), None);
        assert!(reassembler.push(&fragment, &mut []).is_err());
        assert_eq!(reassembler.payload_bits(), Some(163));
        let mut payload = [0; AIS_MAX_PAYLOAD_BYTES];
        assert_eq!(reassembler.take_pending(&mut payload), Ok(Some(21)));
        assert_eq!(reassembler.payload_bits(), Some(163));
        for bits in [163, 169] {
            assert_eq!(
                AisObservation::from_bits(&payload[..21], bits),
                Err(PhyError::InvalidParameter("payload"))
            );
        }
        reassembler.reset();
        assert_eq!(reassembler.payload_bits(), None);
    }
}
