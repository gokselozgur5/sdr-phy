use sdr_dsp::{Iq32, PhyError};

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
