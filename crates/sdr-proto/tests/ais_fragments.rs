use sdr_dsp::PhyError;
use sdr_proto::{
    AisChannel, AisFragment, AisReassembler, AIS_GROUP_CAPACITY, AIS_MAX_FRAGMENT_ARMOR,
};

const PAYLOAD_A: &str = "15M67FC000G?ufbE`FepT@3n00Sa";
const PAYLOAD_B: &str = "15M67FC000G?ufbE`FepT@3n00Sb";
const BYTES_A: [u8; 21] = [
    0x20, 0xea, 0x62, 0xb8, 0x26, 0x03, 0x00, 0xa0, 0xf3, 0x6f, 0x57, 0xa9, 0x85, 0xd6, 0x1e, 0x89,
    0x00, 0x6f, 0x00, 0x10, 0x97,
];
const BYTES_B: [u8; 21] = [
    0x20, 0xea, 0x62, 0xb8, 0x26, 0x03, 0x00, 0xa0, 0xf3, 0x6f, 0x57, 0xa9, 0x85, 0xd6, 0x1e, 0x89,
    0x00, 0x6f, 0x00, 0x10, 0x57,
];

fn pack_armor(armor: &str, fill_bits: u8) -> Vec<u8> {
    let mut bits = Vec::new();
    for ch in armor.chars() {
        let mut value = ch as u8 - 48;
        if value > 40 {
            value -= 8;
        }
        for shift in (0..6).rev() {
            bits.push((value >> shift) & 1);
        }
    }
    bits.truncate(bits.len() - usize::from(fill_bits));
    let mut bytes = vec![0u8; bits.len().div_ceil(8)];
    for (i, bit) in bits.iter().enumerate() {
        bytes[i / 8] |= bit << (i % 8);
    }
    bytes
}

fn fragment(
    total: u8,
    number: u8,
    sequential_id: Option<u8>,
    channel: Option<AisChannel>,
    fill_bits: u8,
    armor: &str,
    tick: u64,
) -> AisFragment {
    let mut stored = [0u8; AIS_MAX_FRAGMENT_ARMOR];
    stored[..armor.len()].copy_from_slice(armor.as_bytes());
    AisFragment {
        total,
        number,
        sequential_id,
        channel,
        fill_bits,
        armor: stored,
        armor_len: armor.len() as u8,
        tick,
    }
}

#[test]
fn locked_payload_bytes_match_table_c1_pack() {
    assert_eq!(pack_armor(PAYLOAD_A, 0), BYTES_A);
    assert_eq!(pack_armor(PAYLOAD_B, 0), BYTES_B);
}

#[test]
fn single_sentence_fragment_emits_original_bytes() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let part = fragment(1, 1, None, Some(AisChannel::A), 0, PAYLOAD_A, 1);
    assert_eq!(reasm.push(&part, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
    assert_eq!(reasm.pending_groups(), 0);
}

#[test]
fn interleave_two_multipart_recordings_recovers_original_bytes() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let a1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    let a2 = fragment(2, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sa", 3);
    let b1 = fragment(2, 1, Some(2), Some(AisChannel::A), 0, "15M67FC000G?uf", 2);
    let b2 = fragment(2, 2, Some(2), Some(AisChannel::A), 0, "bE`FepT@3n00Sb", 4);
    assert_eq!(reasm.push(&a1, &mut out), Ok(None));
    assert_eq!(reasm.push(&b1, &mut out), Ok(None));
    assert_eq!(reasm.pending_groups(), 2);
    assert_eq!(reasm.push(&a2, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
    assert_eq!(reasm.push(&b2, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_B);
    assert_eq!(reasm.pending_groups(), 0);
}

#[test]
fn out_of_order_parts_assemble_by_sentence_number() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let a2 = fragment(2, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sa", 1);
    let a1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 2);
    assert_eq!(reasm.push(&a2, &mut out), Ok(None));
    assert_eq!(reasm.push(&a1, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
}

#[test]
fn channel_is_part_of_the_grouping_key() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let a1 = fragment(2, 1, Some(3), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    let b1 = fragment(2, 1, Some(3), Some(AisChannel::B), 0, "15M67FC000G?uf", 2);
    let a2 = fragment(2, 2, Some(3), Some(AisChannel::A), 0, "bE`FepT@3n00Sa", 3);
    let b2 = fragment(2, 2, Some(3), Some(AisChannel::B), 0, "bE`FepT@3n00Sb", 4);
    assert_eq!(reasm.push(&a1, &mut out), Ok(None));
    assert_eq!(reasm.push(&b1, &mut out), Ok(None));
    assert_eq!(reasm.pending_groups(), 2);
    assert_eq!(reasm.push(&a2, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
    assert_eq!(reasm.push(&b2, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_B);
    let none1 = fragment(2, 1, Some(3), None, 0, "15M67FC000G?uf", 5);
    assert_eq!(reasm.push(&none1, &mut out), Ok(None));
    assert_eq!(reasm.pending_groups(), 1);
}

#[test]
fn annex_f_splits_assemble_to_the_same_bytes() {
    let expected = pack_armor("1P000Oh1IT1svTP2r:43grwb05q4", 0);
    let mut out = [0u8; 21];
    let mut first = AisReassembler::new();
    let a1 = fragment(2, 1, Some(7), Some(AisChannel::A), 0, "1P000Oh1IT1svT", 1);
    let a2 = fragment(2, 2, Some(7), Some(AisChannel::A), 0, "P2r:43grwb05q4", 2);
    assert_eq!(first.push(&a1, &mut out), Ok(None));
    assert_eq!(first.push(&a2, &mut out), Ok(Some(expected.len())));
    assert_eq!(&out[..expected.len()], expected.as_slice());
    let mut second = AisReassembler::new();
    let b1 = fragment(
        2,
        1,
        Some(7),
        Some(AisChannel::A),
        0,
        "1P000Oh1IT1svTP2r:43",
        1,
    );
    let b2 = fragment(2, 2, Some(7), Some(AisChannel::A), 0, "grwb05q4", 2);
    assert_eq!(second.push(&b1, &mut out), Ok(None));
    assert_eq!(second.push(&b2, &mut out), Ok(Some(expected.len())));
    assert_eq!(&out[..expected.len()], expected.as_slice());
}

#[test]
fn fill_bits_drop_from_the_last_six_bit_stream() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 2];
    let part = fragment(1, 1, None, Some(AisChannel::A), 2, "1P", 1);
    assert_eq!(reasm.push(&part, &mut out), Ok(Some(2)));
    assert_eq!(out, [0x60, 0x00]);
    assert_eq!(pack_armor("1P", 2), vec![0x60, 0x00]);
}

#[test]
fn identical_duplicate_is_ignored_until_completion() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let a1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    let a2 = fragment(2, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sa", 2);
    assert_eq!(reasm.push(&a1, &mut out), Ok(None));
    assert_eq!(reasm.push(&a1, &mut out), Ok(None));
    assert_eq!(reasm.push(&a2, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
}

#[test]
fn conflicting_part_restarts_the_group() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let a1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    let conflict = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?ug", 2);
    let a2 = fragment(2, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sa", 3);
    assert_eq!(reasm.push(&a1, &mut out), Ok(None));
    assert_eq!(reasm.push(&conflict, &mut out), Ok(None));
    assert_eq!(reasm.pending_groups(), 1);
    assert_eq!(reasm.push(&a2, &mut out), Ok(Some(21)));
    assert_eq!(
        out.as_slice(),
        pack_armor("15M67FC000G?ugbE`FepT@3n00Sa", 0)
    );
    let mut other = AisReassembler::new();
    assert_eq!(other.push(&a1, &mut out), Ok(None));
    let longer = fragment(3, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sa", 4);
    assert_eq!(other.push(&longer, &mut out), Ok(None));
    assert_eq!(other.pending_groups(), 1);
}

#[test]
fn new_first_part_replaces_a_stale_group() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let x1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    let y1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?ug", 10);
    let y2 = fragment(2, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sb", 11);
    assert_eq!(reasm.push(&x1, &mut out), Ok(None));
    assert_eq!(reasm.push(&y1, &mut out), Ok(None));
    assert_eq!(reasm.push(&y2, &mut out), Ok(Some(21)));
    assert_eq!(
        out.as_slice(),
        pack_armor("15M67FC000G?ugbE`FepT@3n00Sb", 0)
    );
}

#[test]
fn stale_first_part_is_not_joined_after_the_ttl() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let x1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    let y2 = fragment(
        2,
        2,
        Some(1),
        Some(AisChannel::A),
        0,
        "bE`FepT@3n00Sb",
        1000,
    );
    assert_eq!(reasm.push(&x1, &mut out), Ok(None));
    assert_eq!(reasm.push(&y2, &mut out), Ok(None));
    assert_eq!(out, [0u8; 21]);
}

#[test]
fn repeated_part_refreshes_the_group_age() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let first = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    let repeat = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 30);
    let last = fragment(2, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sb", 35);
    assert_eq!(reasm.push(&first, &mut out), Ok(None));
    assert_eq!(reasm.push(&repeat, &mut out), Ok(None));
    assert_eq!(reasm.push(&last, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_B);
}

#[test]
fn expire_drops_incomplete_groups_after_ttl() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let a1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 10);
    let a2 = fragment(2, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sa", 44);
    assert_eq!(reasm.push(&a1, &mut out), Ok(None));
    assert_eq!(reasm.expire(42), 0);
    assert_eq!(reasm.expire(43), 1);
    assert_eq!(reasm.pending_groups(), 0);
    assert_eq!(reasm.push(&a2, &mut out), Ok(None));
    let a1_again = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 45);
    assert_eq!(reasm.push(&a1_again, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
}

#[test]
fn expire_keeps_a_pending_completed_payload() {
    let mut reasm = AisReassembler::new();
    let part = fragment(1, 1, None, Some(AisChannel::A), 0, PAYLOAD_A, 1);
    assert_eq!(
        reasm.push(&part, &mut []),
        Err(PhyError::BufferTooSmall {
            required: 21,
            provided: 0
        })
    );
    assert_eq!(reasm.expire(100), 0);
    let mut out = [0u8; 21];
    assert_eq!(reasm.take_pending(&mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
}

#[test]
fn illegal_fragment_fields_leave_state_unchanged() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let good = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    assert_eq!(reasm.push(&good, &mut out), Ok(None));
    let cases = [
        (
            fragment(0, 1, Some(1), Some(AisChannel::A), 0, PAYLOAD_A, 2),
            "fragment total",
        ),
        (
            fragment(10, 1, Some(1), Some(AisChannel::A), 0, PAYLOAD_A, 2),
            "fragment total",
        ),
        (
            fragment(2, 3, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 2),
            "fragment number",
        ),
        (
            fragment(2, 1, None, Some(AisChannel::A), 0, "15M67FC000G?uf", 2),
            "sequential id",
        ),
        (
            fragment(1, 1, Some(10), Some(AisChannel::A), 0, PAYLOAD_A, 2),
            "sequential id",
        ),
        (
            fragment(1, 1, None, Some(AisChannel::A), 6, PAYLOAD_A, 2),
            "fill bits",
        ),
        (
            fragment(2, 1, Some(1), Some(AisChannel::A), 1, "15M67FC000G?uf", 2),
            "fill bits",
        ),
    ];
    for (part, name) in cases {
        assert_eq!(
            reasm.push(&part, &mut out),
            Err(PhyError::InvalidParameter(name))
        );
        assert_eq!(reasm.pending_groups(), 1);
    }
    let mut empty = fragment(1, 1, None, Some(AisChannel::A), 0, PAYLOAD_A, 3);
    empty.armor_len = 0;
    assert_eq!(
        reasm.push(&empty, &mut out),
        Err(PhyError::InvalidParameter("armor length"))
    );
    empty.armor_len = 63;
    assert_eq!(
        reasm.push(&empty, &mut out),
        Err(PhyError::InvalidParameter("armor length"))
    );
    let mut bad = fragment(1, 1, None, Some(AisChannel::A), 0, PAYLOAD_A, 3);
    bad.armor[0] = b'X';
    assert_eq!(
        reasm.push(&bad, &mut out),
        Err(PhyError::InvalidParameter("armor"))
    );
    let tick = fragment(1, 1, None, Some(AisChannel::A), 0, "`", 3);
    let mut one = [0u8; 1];
    assert_eq!(reasm.push(&tick, &mut one), Ok(Some(1)));
    assert_eq!(one, [0x05]);
    assert_eq!(reasm.pending_groups(), 1);
}

#[test]
fn short_output_keeps_completed_bytes_pending() {
    let mut reasm = AisReassembler::new();
    let a1 = fragment(2, 1, Some(1), Some(AisChannel::A), 0, "15M67FC000G?uf", 1);
    let a2 = fragment(2, 2, Some(1), Some(AisChannel::A), 0, "bE`FepT@3n00Sa", 2);
    let mut out = [0u8; 21];
    assert_eq!(reasm.push(&a1, &mut out), Ok(None));
    assert_eq!(
        reasm.push(&a2, &mut []),
        Err(PhyError::BufferTooSmall {
            required: 21,
            provided: 0
        })
    );
    assert_eq!(reasm.take_pending(&mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
}

#[test]
fn thirty_incomplete_groups_fit_without_eviction() {
    let mut reasm = AisReassembler::new();
    let mut out = [0u8; 21];
    let channels = [None, Some(AisChannel::A), Some(AisChannel::B)];
    let mut tick = 1u64;
    for channel in channels {
        for sequential_id in 0..=9 {
            let part = fragment(
                2,
                1,
                Some(sequential_id),
                channel,
                0,
                "15M67FC000G?uf",
                tick,
            );
            assert_eq!(reasm.push(&part, &mut out), Ok(None));
            tick += 1;
        }
    }
    assert_eq!(reasm.pending_groups(), AIS_GROUP_CAPACITY);
    let done = fragment(2, 2, Some(0), None, 0, "bE`FepT@3n00Sa", tick);
    assert_eq!(reasm.push(&done, &mut out), Ok(Some(21)));
    assert_eq!(reasm.pending_groups(), 29);
    reasm.reset();
    assert_eq!(reasm.pending_groups(), 0);
}

#[test]
fn push_while_pending_keeps_the_new_fragment() {
    let mut reasm = AisReassembler::new();
    let first = fragment(1, 1, None, Some(AisChannel::A), 0, PAYLOAD_A, 1);
    let second = fragment(1, 1, None, Some(AisChannel::A), 0, PAYLOAD_B, 2);
    assert!(reasm.push(&first, &mut []).is_err());
    let mut out = [0u8; 21];
    assert_eq!(
        reasm.push(&second, &mut out),
        Err(PhyError::InvalidParameter("payload pending"))
    );
    assert_eq!(out, [0u8; 21]);
    assert_eq!(reasm.take_pending(&mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_A);
    assert_eq!(reasm.push(&second, &mut out), Ok(Some(21)));
    assert_eq!(out, BYTES_B);
}
