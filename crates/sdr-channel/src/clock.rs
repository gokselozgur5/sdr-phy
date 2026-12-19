use sdr_dsp::PhyError;

const NOMINAL_RATE: u128 = 1_000_000;

#[derive(Clone, Copy)]
pub(crate) struct SampleClock {
    rate: u128,
    next: u128,
}

impl SampleClock {
    pub(crate) fn new(ppm: i32) -> Result<Self, PhyError> {
        let rate = NOMINAL_RATE as i64 + i64::from(ppm);
        if rate <= 0 {
            return Err(PhyError::InvalidParameter(
                "output sample rate must be positive",
            ));
        }
        Ok(Self {
            rate: rate as u128,
            next: 0,
        })
    }

    pub(crate) fn reset(&mut self) {
        self.next = 0;
    }

    pub(crate) fn position(self, index: usize) -> (usize, f64) {
        let ticks = self.next + index as u128 * NOMINAL_RATE;
        let whole = (ticks / self.rate) as usize;
        let fraction = (ticks % self.rate) as f64 / self.rate as f64;
        (whole, fraction)
    }

    // The caller supplies the number of input intervals from the current anchor.
    pub(crate) fn plan(self, intervals: usize) -> Result<(usize, Self), PhyError> {
        let end = intervals as u128 * self.rate;
        let count = end
            .checked_sub(self.next)
            .map_or(0, |span| span / NOMINAL_RATE + 1);
        let next = self.next + count * NOMINAL_RATE - end;
        let count = usize::try_from(count)
            .map_err(|_| PhyError::InvalidParameter("output sample count exceeds usize"))?;
        Ok((count, Self { next, ..self }))
    }
}

#[cfg(test)]
mod tests {
    use super::{SampleClock, NOMINAL_RATE};

    #[test]
    fn clock_offset_stays_within_one_output_period() {
        for ppm in [-999_999, -333, 0, 333, i32::MAX] {
            let mut clock = SampleClock::new(ppm).unwrap();
            for intervals in (1..=257).cycle().take(10_000) {
                let (_, next) = clock.plan(intervals).unwrap();
                assert!((1..=NOMINAL_RATE).contains(&next.next));
                clock = next;
            }
        }
    }
}
