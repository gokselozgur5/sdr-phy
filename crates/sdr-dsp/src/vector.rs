use crate::Iq32;

/// Inner product of real taps with a newest-first IQ window.
///
/// Unsupported widths use the scalar kernel for the whole product.
pub fn fir_product(taps: &[f32], window: &[Iq32], width: usize) -> Iq32 {
    let _ = width;
    product_scalar(taps, window)
}

fn product_scalar(taps: &[f32], window: &[Iq32]) -> Iq32 {
    let mut sum = Iq32::default();
    for (&tap, sample) in taps.iter().zip(window) {
        sum.re += tap * sample.re;
        sum.im += tap * sample.im;
    }
    sum
}
