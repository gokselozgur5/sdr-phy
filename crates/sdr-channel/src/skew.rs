use sdr_dsp::Iq32;

fn interpolate(anchor: Iq32, samples: &[Iq32], (whole, fraction): (usize, f64)) -> Iq32 {
    let left = if whole == 0 {
        anchor
    } else {
        samples[whole - 1]
    };
    if fraction == 0.0 {
        return left;
    }
    let right = samples[whole];
    let lerp = |a: f32, b: f32| (f64::from(a) + fraction * (f64::from(b) - f64::from(a))) as f32;
    Iq32 {
        re: lerp(left.re, right.re),
        im: lerp(left.im, right.im),
    }
}
