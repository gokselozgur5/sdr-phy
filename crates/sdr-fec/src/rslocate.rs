use sdr_dsp::PhyError;

use crate::{gf_inv, gf_mul, GF_PRIMITIVE, RS_2T, RS_FCR, RS_N, RS_PRIM};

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

/// Writes the error locator of a codeword, low degree first.
///
/// The locator is the product of (1 + X_j x) with X_j = alpha^(11 * (254 - j))
/// for each wrong byte `j`. Returns its degree. Errors leave `locator` untouched.
pub fn rs_error_locator(word: &[u8], locator: &mut [u8]) -> Result<usize, PhyError> {
    let (terms, length) = berlekamp_massey(&rs_syndromes(word)?)?;
    let required = length + 1;
    if locator.len() < required {
        return Err(PhyError::BufferTooSmall {
            required,
            provided: locator.len(),
        });
    }
    locator[..required].copy_from_slice(&terms[..required]);
    Ok(length)
}

/// Berlekamp-Massey. Returns the locator, low degree first, and its length.
fn berlekamp_massey(syndromes: &[u8; RS_2T]) -> Result<([u8; RS_2T + 1], usize), PhyError> {
    let mut locator = [0; RS_2T + 1];
    locator[0] = 1;
    let mut previous = locator;
    let (mut length, mut shift, mut last) = (0, 1, 1);
    for n in 0..RS_2T {
        let delta = (0..=length).fold(0, |sum, i| sum ^ gf_mul(locator[i], syndromes[n - i]));
        if delta == 0 {
            shift += 1;
            continue;
        }
        let scale = gf_mul(delta, gf_inv(last)?);
        let saved = locator;
        for i in shift..=RS_2T {
            locator[i] ^= gf_mul(scale, previous[i - shift]);
        }
        if 2 * length <= n {
            (length, previous, last, shift) = (n + 1 - length, saved, delta, 1);
        } else {
            shift += 1;
        }
    }
    Ok((locator, length))
}
