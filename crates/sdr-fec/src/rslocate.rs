use sdr_dsp::PhyError;

use crate::{gf_inv, gf_mul, GF_FIELD_POLY, RS_2T, RS_FCR, RS_N, RS_PRIM, RS_T};

/// ROOTS[p] is alpha^(RS_PRIM * p), built at compile time.
const ROOTS: [u8; RS_N] = root_table();

const fn root_table() -> [u8; RS_N] {
    let mut table = [0; RS_N];
    let (mut value, mut exponent) = (1u8, 0);
    while exponent < RS_N * RS_PRIM as usize {
        if exponent % RS_PRIM as usize == 0 {
            table[exponent / RS_PRIM as usize] = value;
        }
        // Multiply by GF_PRIMITIVE, which is x: shift and reduce.
        let carry = value & 0x80 != 0;
        value <<= 1;
        if carry {
            value ^= GF_FIELD_POLY as u8;
        }
        exponent += 1;
    }
    table
}

/// Returns alpha^(RS_PRIM * power).
fn root_power(power: usize) -> u8 {
    ROOTS[power % RS_N]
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
///
/// A damaged word is `UncorrectableFrame`; a wrong call is `InvalidParameter`
/// or `BufferTooSmall`.
pub fn rs_error_locator(word: &[u8], locator: &mut [u8]) -> Result<usize, PhyError> {
    let (terms, length, _) = locate(word)?;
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

/// Writes the wrong byte indices of a codeword in ascending order.
///
/// Returns their count. Errors leave `positions` untouched.
///
/// A damaged word is `UncorrectableFrame`; a wrong call is `InvalidParameter`
/// or `BufferTooSmall`.
pub fn rs_error_positions(word: &[u8], positions: &mut [usize]) -> Result<usize, PhyError> {
    let (_, count, found) = locate(word)?;
    if positions.len() < count {
        return Err(PhyError::BufferTooSmall {
            required: count,
            provided: positions.len(),
        });
    }
    positions[..count].copy_from_slice(&found[..count]);
    Ok(count)
}

/// Corrects up to 16 wrong bytes of a codeword in place.
///
/// Returns the count of corrected bytes. Syndromes are rechecked before the
/// write, so errors leave `word` untouched.
///
/// A damaged word is `UncorrectableFrame`; a wrong call is `InvalidParameter`.
pub fn rs_correct(word: &mut [u8]) -> Result<usize, PhyError> {
    let (terms, count, found) = locate(word)?;
    apply(word, &terms[..=count], &found[..count])?;
    Ok(count)
}

/// Corrects a codeword whose erased byte indices are known, in place.
///
/// Succeeds when twice the unlisted wrong bytes plus the erasures is at most
/// 32. Returns the errata count: every listed index, including bytes that were
/// already right, plus the located errors. Errors leave `word` untouched.
///
/// A word beyond that budget is not always rejected: the result can be `Ok` with
/// a valid codeword that differs from the one sent. This is likely from about 28
/// erasures and certain at 32, where no parity is left. Check the payload with a
/// CRC when the erasure list is long.
///
/// A rejected word is `UncorrectableFrame`; a wrong call is `InvalidParameter`.
pub fn rs_correct_erasures(word: &mut [u8], erasures: &[usize]) -> Result<usize, PhyError> {
    let syndromes = rs_syndromes(word)?;
    let erased = erasures.len();
    if erased > RS_2T {
        return Err(PhyError::InvalidParameter("erasure count"));
    }
    let (mut gamma, mut seen) = ([0; RS_2T + 1], [false; RS_N]);
    gamma[0] = 1;
    for (degree, &index) in erasures.iter().enumerate() {
        if index >= RS_N || core::mem::replace(&mut seen[index], true) {
            return Err(PhyError::InvalidParameter("erasure index"));
        }
        // Multiply by (1 + X_j x), highest term first.
        let x = root_power(RS_N - 1 - index);
        for i in (1..=degree + 1).rev() {
            gamma[i] ^= gf_mul(x, gamma[i - 1]);
        }
    }
    // Terms from `erased` up of syndromes times gamma depend on errors only.
    let modified: [u8; RS_2T] =
        core::array::from_fn(|k| (0..=k).fold(0, |s, i| s ^ gf_mul(gamma[i], syndromes[k - i])));
    let (lambda, errors) = berlekamp_massey(&modified[erased..])?;
    if 2 * errors + erased > RS_2T {
        return Err(PhyError::UncorrectableFrame);
    }
    let count = errors + erased;
    let mut locator = [0; RS_2T + 1];
    for (i, &a) in lambda[..=errors].iter().enumerate() {
        for (j, &b) in gamma[..=erased].iter().enumerate() {
            locator[i + j] ^= gf_mul(a, b);
        }
    }
    let mut found = [0; RS_2T];
    find_roots(&locator[..=count], &mut found[..count])?;
    apply(word, &locator[..=count], &found[..count])?;
    Ok(count)
}

/// Applies the Forney magnitude at every position, one per locator degree.
///
/// Syndromes are rechecked before the write, so errors leave `word` untouched.
fn apply(word: &mut [u8], locator: &[u8], positions: &[usize]) -> Result<(), PhyError> {
    let syndromes = rs_syndromes(word)?;
    let mut corrected = [0; RS_N];
    corrected.copy_from_slice(word);
    for &index in positions {
        corrected[index] ^= magnitude(&syndromes, locator, index)?;
    }
    if rs_syndromes(&corrected)? != [0; RS_2T] {
        return Err(PhyError::UncorrectableFrame);
    }
    word.copy_from_slice(&corrected);
    Ok(())
}

/// Forney magnitude of the error at byte `index`, one root of `locator`.
///
/// `locator` holds the terms up to its degree, low degree first.
fn magnitude(syndromes: &[u8; RS_2T], locator: &[u8], index: usize) -> Result<u8, PhyError> {
    // The inverse of X_j, as a power of the root stepper.
    let inverse = index + 1;
    let y = root_power(inverse);
    let (mut omega, mut derivative, mut power) = (0, 0, 1);
    for k in 0..locator.len() - 1 {
        let term = (0..=k).fold(0, |sum, i| sum ^ gf_mul(locator[i], syndromes[k - i]));
        omega ^= gf_mul(term, power);
        if k % 2 == 0 {
            derivative ^= gf_mul(locator[k + 1], power);
        }
        power = gf_mul(power, y);
    }
    // X_j^(1 - FCR) equals the inverse raised to FCR - 1.
    let scale = root_power(inverse * (usize::from(RS_FCR) - 1));
    let reciprocal = gf_inv(derivative).map_err(|_| PhyError::UncorrectableFrame)?;
    Ok(gf_mul(scale, gf_mul(omega, reciprocal)))
}

type Located = ([u8; RS_2T + 1], usize, [usize; RS_T]);

/// Derives the locator and requires one root in the word per degree.
fn locate(word: &[u8]) -> Result<Located, PhyError> {
    let (terms, length) = berlekamp_massey(&rs_syndromes(word)?)?;
    let inconsistent = PhyError::UncorrectableFrame;
    if length > RS_T {
        return Err(inconsistent);
    }
    let mut found = [0; RS_T];
    find_roots(&terms[..=length], &mut found[..length])?;
    Ok((terms, length, found))
}

/// Writes the byte indices whose X_j inverse is a root of `locator`.
///
/// Requires one distinct root in the word per degree: `found.len()` of them.
fn find_roots(locator: &[u8], found: &mut [usize]) -> Result<(), PhyError> {
    let inconsistent = PhyError::UncorrectableFrame;
    let mut count = 0;
    for index in 0..RS_N {
        let x = root_power(RS_N - 1 - index);
        // Reversed evaluation: zero exactly when 1/X_j is a locator root.
        if locator.iter().fold(0, |s, &c| gf_mul(s, x) ^ c) == 0 {
            *found.get_mut(count).ok_or(inconsistent)? = index;
            count += 1;
        }
    }
    if count != found.len() {
        return Err(inconsistent);
    }
    Ok(())
}

/// Berlekamp-Massey over at most 32 syndromes.
///
/// Returns the locator, low degree first, and its length.
fn berlekamp_massey(syndromes: &[u8]) -> Result<([u8; RS_2T + 1], usize), PhyError> {
    let mut locator = [0; RS_2T + 1];
    locator[0] = 1;
    let mut previous = locator;
    let (mut length, mut shift, mut last) = (0, 1, 1);
    for n in 0..syndromes.len() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GF_PRIMITIVE;

    #[test]
    fn root_power_matches_repeated_multiplication() {
        assert_ne!(root_power(1), GF_PRIMITIVE);
        for power in 0..RS_N {
            let mut expected = 1;
            for _ in 0..usize::from(RS_PRIM) * power % RS_N {
                expected = gf_mul(expected, GF_PRIMITIVE);
            }
            assert_eq!(root_power(power), expected, "power {power}");
        }
    }
}
