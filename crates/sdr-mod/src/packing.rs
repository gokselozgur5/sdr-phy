use sdr_dsp::{Iq32, PhyError};

use crate::{llr::check_capacity, ConstellationMapper};

const BLOCK_BITS: usize = 64;

/// Maps complete groups from the first `bit_len` bits, least significant first.
///
/// The incomplete final group is stored unpacked in `remainder`. Returns the
/// number of symbols and remainder bits written. No heap allocation is made.
///
/// Invalid lengths, widths outside 1 to 64 and short buffers leave both outputs
/// unchanged. A mapper error may leave earlier blocks of symbols written.
pub fn map_packed_bits(
    mapper: &(impl ConstellationMapper + ?Sized),
    bytes: &[u8],
    bit_len: usize,
    symbols: &mut [Iq32],
    remainder: &mut [u8],
) -> Result<(usize, usize), PhyError> {
    if bit_len.div_ceil(8) > bytes.len() {
        return Err(PhyError::InvalidParameter("bit_len"));
    }
    let width = mapper.bits_per_symbol();
    if !(1..=BLOCK_BITS).contains(&width) {
        return Err(PhyError::InvalidParameter("bits per symbol"));
    }
    let (count, partial) = (bit_len / width, bit_len % width);
    check_capacity(count, symbols.len())?;
    check_capacity(partial, remainder.len())?;

    let bit_at = |index: usize| (bytes[index / 8] >> (index % 8)) & 1;
    let mut block = [0; BLOCK_BITS];
    let per_block = BLOCK_BITS / width;
    for (index, output) in symbols[..count].chunks_mut(per_block).enumerate() {
        let start = index * per_block * width;
        let bits = &mut block[..output.len() * width];
        for (offset, bit) in bits.iter_mut().enumerate() {
            *bit = bit_at(start + offset);
        }
        mapper.map_bits(bits, output)?;
    }
    for (offset, bit) in remainder[..partial].iter_mut().enumerate() {
        *bit = bit_at(count * width + offset);
    }
    Ok((count, partial))
}
