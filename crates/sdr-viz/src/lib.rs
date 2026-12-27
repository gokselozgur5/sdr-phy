#![forbid(unsafe_code)]

use sdr_dsp::{DspBlock, Fft, Iq32, PhyError};

mod density;
#[cfg(feature = "webgpu")]
mod gpu;
mod peak_hold;
mod scatter;
mod spectral_axis;
mod waterfall;

pub use density::ConstellationDensity;
#[cfg(feature = "webgpu")]
pub use gpu::{ConstellationBuffer, WaterfallTexture};
pub use peak_hold::PeakHold;
pub use scatter::ConstellationHistory;
pub use spectral_axis::SpectralAxis;
pub use waterfall::Waterfall;
/// The GPU library behind `WaterfallTexture` and `ConstellationBuffer`,
/// so callers build a matching device.
#[cfg(feature = "webgpu")]
pub use wgpu;

/// Minimum displayed power in dB relative to a unit-amplitude complex tone.
pub const DISPLAY_FLOOR_DB: f32 = -120.0;

/// Offline spectrum analysis with rectangular windows and configurable overlap.
pub struct Spectrum {
    fft: Fft,
    frame_len: usize,
    hop: usize,
}

impl Spectrum {
    /// Sets a power-of-two frame length and a hop from one through that length.
    pub fn new(frame_len: usize, hop: usize) -> Result<Self, PhyError> {
        let fft = Fft::new(frame_len)?;
        if hop == 0 || hop > frame_len {
            return Err(PhyError::InvalidParameter("hop"));
        }
        Ok(Self {
            fft,
            frame_len,
            hop,
        })
    }

    /// Returns complete rows in time order and bins in native FFT order.
    /// Ignores a partial tail and rejects input shorter than one frame.
    /// A non-finite `re` or `im` anywhere in the input, the ignored tail
    /// included, returns `PhyError::InvalidParameter("sample")`.
    /// Finite samples large enough to overflow the transform return the same error.
    pub fn rows(&mut self, samples: &[Iq32]) -> Result<Vec<Vec<f32>>, PhyError> {
        if samples.len() < self.frame_len {
            return Err(PhyError::InvalidParameter("length"));
        }
        if samples
            .iter()
            .any(|s| !s.re.is_finite() || !s.im.is_finite())
        {
            return Err(PhyError::InvalidParameter("sample"));
        }
        let mut bins = vec![Iq32::default(); self.frame_len];
        let scale = 1.0 / self.frame_len as f32;
        samples
            .windows(self.frame_len)
            .step_by(self.hop)
            .map(|frame| {
                self.fft.process(frame, &mut bins)?;
                bins.iter()
                    .map(|bin| {
                        let amplitude = (bin.re * scale).hypot(bin.im * scale);
                        if !amplitude.is_finite() {
                            return Err(PhyError::InvalidParameter("sample"));
                        }
                        Ok((20.0 * amplitude.log10()).max(DISPLAY_FLOOR_DB))
                    })
                    .collect::<Result<Vec<f32>, PhyError>>()
            })
            .collect()
    }
}
