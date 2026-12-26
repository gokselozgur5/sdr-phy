use sdr_dsp::PhyError;

use crate::{gf_mul, GF_PRIMITIVE, RS_2T, RS_FCR, RS_N, RS_PRIM};

/// Returns alpha^(RS_PRIM * power).
fn root_power(power: usize) -> u8 {
    let exponent = usize::from(RS_PRIM) * power % RS_N;
    (0..exponent).fold(1, |value, _| gf_mul(value, GF_PRIMITIVE))
}

/// Computes the 32 syndromes of a 255-byte RS(255,223) codeword.
///
/// Byte `j` has degree `254 - j`. Syndrome `i` is the word evaluated at
/// alpha^(11 * (112 + i)).
pub fn rs_syndromes(word: &[u8]) -> Result<[u8; RS_2T], PhyError> {
    if word.len() != RS_N {
        return Err(PhyError::InvalidParameter("codeword length"));
    }
    Ok(core::array::from_fn(|i| {
        let root = root_power(usize::from(RS_FCR) + i);
        word.iter().fold(0, |sum, &byte| gf_mul(sum, root) ^ byte)
    }))
}
