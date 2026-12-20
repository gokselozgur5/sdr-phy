use crate::Iq32;

/// Portable four-lane width used by the vector FIR kernel.
pub const FIR_VECTOR_WIDTH: usize = 4;
/// Portable eight-lane width used by the vector FIR kernel.
pub const FIR_VECTOR_WIDTH_WIDE: usize = 8;

/// Inner product of real taps with a newest-first IQ window.
///
/// Widths [`FIR_VECTOR_WIDTH`] and [`FIR_VECTOR_WIDTH_WIDE`] use the portable
/// vector kernel and a scalar tail. Any other width uses the scalar kernel.
pub fn fir_product(taps: &[f32], window: &[Iq32], width: usize) -> Iq32 {
    match width {
        FIR_VECTOR_WIDTH => product_lanes::<FIR_VECTOR_WIDTH>(taps, window),
        FIR_VECTOR_WIDTH_WIDE => product_lanes::<FIR_VECTOR_WIDTH_WIDE>(taps, window),
        _ => product_scalar(taps, window),
    }
}

fn product_lanes<const LANES: usize>(taps: &[f32], window: &[Iq32]) -> Iq32 {
    let n = taps.len().min(window.len());
    let mut sum = Iq32::default();
    let mut index = 0;
    while index + LANES <= n {
        let mut prod_re = [0.0_f32; LANES];
        let mut prod_im = [0.0_f32; LANES];
        for lane in 0..LANES {
            prod_re[lane] = taps[index + lane] * window[index + lane].re;
            prod_im[lane] = taps[index + lane] * window[index + lane].im;
        }
        for lane in 0..LANES {
            sum.re += prod_re[lane];
            sum.im += prod_im[lane];
        }
        index += LANES;
    }
    let tail = product_scalar(&taps[index..n], &window[index..n]);
    sum.re += tail.re;
    sum.im += tail.im;
    sum
}

pub(crate) fn convolve_history(
    taps: &[f32],
    history: &[Iq32],
    newest: usize,
    width: usize,
) -> Iq32 {
    let (older, newer) = history.split_at(newest);
    let split = newer.len().min(taps.len());
    let mut sum = fir_product(&taps[..split], newer, width);
    if split < taps.len() {
        let rest = fir_product(&taps[split..], older, width);
        sum.re += rest.re;
        sum.im += rest.im;
    }
    sum
}

fn product_scalar(taps: &[f32], window: &[Iq32]) -> Iq32 {
    let mut sum = Iq32::default();
    for (&tap, sample) in taps.iter().zip(window) {
        sum.re += tap * sample.re;
        sum.im += tap * sample.im;
    }
    sum
}
