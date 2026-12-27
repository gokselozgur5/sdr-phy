use crate::ResourceMap;
use sdr_dsp::{Iq32, PhyError};

/// How [`equalize`] inverts the channel gain `h` of a data bin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Equalizer {
    /// `r / h`. A bin whose gain is zero becomes zero.
    ZeroForcing,
    /// `conj(h) * r / (|h|^2 + noise_variance)`, for unit-power data.
    Mmse { noise_variance: f32 },
}

/// `value * conj(gain) / (|gain|^2 + noise)`, or `None` if that is not finite.
fn divide(value: Iq32, gain: Iq32, noise: f32) -> Option<Iq32> {
    let (a, b) = (f64::from(value.re), f64::from(value.im));
    let (c, d) = (f64::from(gain.re), f64::from(gain.im));
    let power = c * c + d * d + f64::from(noise);
    let re = ((a * c + b * d) / power) as f32;
    let im = ((b * c - a * d) / power) as f32;
    (re.is_finite() && im.is_finite()).then_some(Iq32 { re, im })
}

/// Estimate the channel at each pilot as `received / sent`.
///
/// Returns the number of estimates. A length mismatch, a short output, a zero
/// sent pilot or a non-finite result is an error and leaves the output unchanged.
pub fn estimate_pilots(
    sent: &[Iq32],
    received: &[Iq32],
    estimates: &mut [Iq32],
) -> Result<usize, PhyError> {
    let pairs = || received.iter().zip(sent);
    if sent.len() != received.len() || pairs().any(|(&y, &p)| divide(y, p, 0.0).is_none()) {
        return Err(PhyError::InvalidParameter("pilot values"));
    }
    if estimates.len() < sent.len() {
        return Err(PhyError::BufferTooSmall {
            required: sent.len(),
            provided: estimates.len(),
        });
    }
    for (estimate, (&y, &p)) in estimates.iter_mut().zip(pairs()) {
        *estimate = divide(y, p, 0.0).unwrap_or(Iq32 { re: 0.0, im: 0.0 });
    }
    Ok(sent.len())
}

/// Data and pilot bins of `map`, read by demapping a symbol of bin indices.
fn positions<'w>(
    map: &ResourceMap,
    len: usize,
    work: &'w mut [usize],
) -> Result<(&'w [usize], &'w [usize]), PhyError> {
    let required = len.saturating_mul(3);
    if work.len() < required {
        return Err(PhyError::BufferTooSmall {
            required,
            provided: work.len(),
        });
    }
    let (ramp, rest) = work[..required].split_at_mut(len);
    let (data, pilots) = rest.split_at_mut(len);
    ramp.iter_mut().enumerate().for_each(|(i, bin)| *bin = i);
    data.fill(usize::MAX);
    pilots.fill(usize::MAX);
    if map.demap(ramp, data, pilots)? != 1 {
        return Err(PhyError::InvalidParameter("one symbol"));
    }
    let used = |list: &[usize]| list.iter().take_while(|&&bin| bin != usize::MAX).count();
    let (data_len, pilot_len) = (used(data), used(pilots));
    Ok((&data[..data_len], &pilots[..pilot_len]))
}

/// Gain at `bin`: linear in bin index between pilots, nearest pilot outside them.
fn gain_at(bin: usize, pilots: &[usize], estimates: &[Iq32]) -> Iq32 {
    let known = || pilots.iter().copied().zip(estimates.iter().copied());
    let below = known()
        .filter(|&(at, _)| at <= bin)
        .max_by_key(|&(at, _)| at);
    let above = known()
        .filter(|&(at, _)| at >= bin)
        .min_by_key(|&(at, _)| at);
    match (below, above) {
        (Some((i, a)), Some((j, b))) if i < j => {
            let t = (bin - i) as f64 / (j - i) as f64;
            let mix = |a: f32, b: f32| (f64::from(a) * (1.0 - t) + f64::from(b) * t) as f32;
            Iq32 {
                re: mix(a.re, b.re),
                im: mix(a.im, b.im),
            }
        }
        (Some((_, gain)), _) | (_, Some((_, gain))) => gain,
        (None, None) => Iq32 { re: 0.0, im: 0.0 },
    }
}
