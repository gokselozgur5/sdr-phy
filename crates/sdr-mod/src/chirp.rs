use core::f64::consts::TAU;
use sdr_dsp::{DspBlock, Fft, Iq32, PhyError};

const MIN_SPREADING_FACTOR: u8 = 7;
const MAX_SPREADING_FACTOR: u8 = 12;

/// Relative power margin within which two bins count as tied (transform rounding).
const TIE_MARGIN: f32 = 1e-4;

/// Strongest dechirped bin of one window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChirpPeak {
    /// Strongest bin.
    pub bin: u16,
    /// Share of the window energy held by `bin`, from 0 to 1.
    pub confidence: f32,
    /// Estimated tone offset from `bin` in bins, within `-0.5..=0.5`.
    /// Exact for one noiseless tone; not meaningful when `ambiguous` is set.
    pub displacement: f32,
    /// Another bin is as strong as `bin`, within rounding.
    pub ambiguous: bool,
}

/// Offline cyclic chirp generator sampled at the chip rate.
///
/// Spreading factors 7 through 12 emit `2^SF` chips per symbol. The sample
/// rate equals the configured bandwidth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chirp {
    chips: usize,
    /// `f64::to_bits` of the bandwidth, so that `Eq` stays derivable.
    bandwidth_bits: u64,
}

impl Chirp {
    /// Builds a generator for a supported spreading factor and bandwidth.
    ///
    /// `bandwidth` is in hertz and must be finite and positive.
    pub fn new(spreading_factor: u8, bandwidth: f64) -> Result<Self, PhyError> {
        if !(MIN_SPREADING_FACTOR..=MAX_SPREADING_FACTOR).contains(&spreading_factor) {
            return Err(PhyError::InvalidParameter("spreading factor"));
        }
        if !bandwidth.is_finite() || bandwidth <= 0.0 {
            return Err(PhyError::InvalidParameter("bandwidth"));
        }
        Ok(Self {
            chips: 1 << spreading_factor,
            bandwidth_bits: bandwidth.to_bits(),
        })
    }

    /// Returns the number of chips written for each symbol.
    pub fn chips_per_symbol(&self) -> usize {
        self.chips
    }

    /// Returns the bandwidth passed to [`Self::new`], in hertz.
    pub fn bandwidth(&self) -> f64 {
        f64::from_bits(self.bandwidth_bits)
    }

    /// Returns the sample rate in hertz, which equals the bandwidth.
    pub fn sample_rate(&self) -> f64 {
        self.bandwidth()
    }

    /// Returns the duration of one symbol in seconds: chips over bandwidth.
    ///
    /// It is infinite when the bandwidth is too small to divide by.
    pub fn symbol_duration(&self) -> f64 {
        self.chips as f64 / self.bandwidth()
    }

    /// Writes cyclic chirp samples for `symbols` into `output`.
    ///
    /// Each symbol occupies [`Self::chips_per_symbol`] samples. Out-of-range
    /// symbols and a short destination are rejected before any write.
    pub fn modulate(&self, symbols: &[u16], output: &mut [Iq32]) -> Result<usize, PhyError> {
        if symbols
            .iter()
            .any(|&symbol| usize::from(symbol) >= self.chips)
        {
            return Err(PhyError::InvalidParameter("symbol"));
        }
        let required = symbols
            .len()
            .checked_mul(self.chips)
            .ok_or(PhyError::InvalidParameter("symbol count"))?;
        crate::llr::check_capacity(required, output.len())?;
        let dest = &mut output[..required];
        for (&symbol, slot) in symbols.iter().zip(dest.chunks_exact_mut(self.chips)) {
            self.write_symbol(symbol, slot);
        }
        Ok(required)
    }

    fn dechirp(&self, window: &[Iq32], mixed: &mut [Iq32]) {
        self.write_symbol(0, mixed);
        let scale = peak_component(window);
        for (slot, &sample) in mixed.iter_mut().zip(window) {
            let unit = Iq32 {
                re: sample.re / scale,
                im: sample.im / scale,
            };
            *slot = unit * slot.conj();
        }
    }

    fn write_symbol(&self, symbol: u16, output: &mut [Iq32]) {
        let chips = self.chips as f64;
        for (index, sample) in output.iter_mut().enumerate() {
            let chip = ((index + usize::from(symbol)) % self.chips) as f64;
            let turns = chip * chip / (2.0 * chips) - chip / 2.0;
            let (sin, cos) = (turns * TAU).sin_cos();
            *sample = Iq32 {
                re: cos as f32,
                im: sin as f32,
            };
        }
    }
}

/// Chirp demodulator that owns the transform plan for one [`Chirp`].
pub struct ChirpDemodulator {
    chirp: Chirp,
    fft: Fft,
}

impl ChirpDemodulator {
    /// Builds the transform plan for windows of `chirp`.
    pub fn new(chirp: Chirp) -> Result<Self, PhyError> {
        Ok(Self {
            chirp,
            fft: Fft::new(chirp.chips)?,
        })
    }

    /// Recovers one symbol per window by conjugate mixing and peak search.
    ///
    /// Equal peak powers resolve to the lower bin.
    /// Windows must be complete, symbol aligned, finite and not all zero; each
    /// is rescaled so its amplitude cannot overflow the transform. `scratch`
    /// holds at least two windows of working samples, so no buffer is allocated
    /// here. Errors leave `output` unchanged.
    pub fn demodulate(
        &mut self,
        samples: &[Iq32],
        scratch: &mut [Iq32],
        output: &mut [u16],
    ) -> Result<usize, PhyError> {
        if !samples.len().is_multiple_of(self.chirp.chips) {
            return Err(PhyError::InvalidParameter("sample count"));
        }
        let symbols = samples.len() / self.chirp.chips;
        crate::llr::check_capacity(symbols, output.len())?;
        crate::llr::check_capacity(2 * self.chirp.chips, scratch.len())?;
        for window in samples.chunks_exact(self.chirp.chips) {
            check_window(window)?;
        }
        let (mixed, spectrum) = scratch[..2 * self.chirp.chips].split_at_mut(self.chirp.chips);
        for (window, symbol) in samples.chunks_exact(self.chirp.chips).zip(output) {
            self.chirp.dechirp(window, mixed);
            self.fft.process(mixed, spectrum)?;
            *symbol = peak_bin(spectrum);
        }
        Ok(symbols)
    }

    /// Reports the strongest bin of exactly one window.
    ///
    /// `scratch` holds at least two windows of working samples. The window
    /// requirements are those of [`Self::demodulate`].
    pub fn demodulate_peak(
        &mut self,
        window: &[Iq32],
        scratch: &mut [Iq32],
    ) -> Result<ChirpPeak, PhyError> {
        if window.len() != self.chirp.chips {
            return Err(PhyError::InvalidParameter("sample count"));
        }
        crate::llr::check_capacity(2 * self.chirp.chips, scratch.len())?;
        check_window(window)?;
        let (mixed, spectrum) = scratch[..2 * self.chirp.chips].split_at_mut(self.chirp.chips);
        self.chirp.dechirp(window, mixed);
        self.fft.process(mixed, spectrum)?;
        Ok(report_peak(spectrum))
    }
}

fn check_window(window: &[Iq32]) -> Result<(), PhyError> {
    if !window.iter().all(|s| s.re.is_finite() && s.im.is_finite()) {
        return Err(PhyError::InvalidParameter("samples"));
    }
    if peak_component(window) == 0.0 {
        return Err(PhyError::InvalidParameter("silent window"));
    }
    Ok(())
}

fn peak_component(window: &[Iq32]) -> f32 {
    window
        .iter()
        .fold(0.0, |peak, s| peak.max(s.re.abs()).max(s.im.abs()))
}

fn peak_bin(spectrum: &[Iq32]) -> u16 {
    let mut peak = (0, 0.0);
    for (bin, value) in (0u16..).zip(spectrum) {
        let power = value.norm_sqr();
        if power > peak.1 {
            peak = (bin, power);
        }
    }
    peak.0
}

fn report_peak(spectrum: &[Iq32]) -> ChirpPeak {
    let bin = peak_bin(spectrum);
    let peak = spectrum[usize::from(bin)].norm_sqr();
    let total: f32 = spectrum.iter().map(|value| value.norm_sqr()).sum();
    let floor = peak * (1.0 - TIE_MARGIN);
    let tied = spectrum.iter().filter(|v| v.norm_sqr() >= floor).count();
    ChirpPeak {
        bin,
        confidence: peak / total,
        displacement: displacement(spectrum, usize::from(bin)),
        ambiguous: tied > 1,
    }
}

/// Candan's three-bin estimator, taking the neighbours cyclically.
fn displacement(spectrum: &[Iq32], bin: usize) -> f32 {
    let chips = spectrum.len();
    let at = |index: usize| {
        let value = spectrum[index % chips];
        (f64::from(value.re), f64::from(value.im))
    };
    let (below, mid, above) = (at(bin + chips - 1), at(bin), at(bin + 1));
    let num = (below.0 - above.0, below.1 - above.1);
    let den = (
        2.0 * mid.0 - below.0 - above.0,
        2.0 * mid.1 - below.1 - above.1,
    );
    let power = den.0 * den.0 + den.1 * den.1;
    if power == 0.0 {
        return 0.0;
    }
    let ratio = (num.0 * den.0 + num.1 * den.1) / power;
    let step = TAU / (2.0 * chips as f64);
    ((step.tan() * ratio).atan() / step).clamp(-0.5, 0.5) as f32
}
