use sdr_dsp::Iq32;

// Two cascaded [-0.25, 0, 0.5, 0, -0.25] stages, with zero taps omitted.
const TAPS: [f32; 5] = [0.0625, -0.25, 0.375, -0.25, 0.0625];

#[derive(Default)]
struct BandEdge {
    history: [Iq32; 9],
}

impl BandEdge {
    fn push(&mut self, sample: Iq32) -> Iq32 {
        self.history.rotate_right(1);
        self.history[0] = sample;
        let mut output = Iq32::default();
        for (&tap, sample) in TAPS.iter().zip(self.history.iter().step_by(2)) {
            output.re += tap * sample.re;
            output.im += tap * sample.im;
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_edge_impulse_response() {
        let mut filter = BandEdge::default();
        for (index, coefficient) in [1, 0, -4, 0, 6, 0, -4, 0, 1, 0].into_iter().enumerate() {
            let sample = if index == 0 {
                Iq32 { re: 1.0, im: -2.0 }
            } else {
                Iq32::default()
            };
            let tap = coefficient as f32 / 16.0;
            assert_eq!(
                filter.push(sample),
                Iq32 {
                    re: tap,
                    im: -2.0 * tap
                }
            );
        }
    }
}
