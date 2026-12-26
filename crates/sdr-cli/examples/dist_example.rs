//! Prints the sample count and mean power of the checked-in cu8 recording.
//!
//! Power is relative to a full-scale component of 1.0.

use sdr_cli::iqfile::{IqFileError, IqFileReader};
use sdr_dsp::Iq32;
use std::path::Path;

/// Why a recording could not be inspected.
#[derive(Debug)]
pub enum InspectError {
    /// Only `.cu8` recordings can be decoded.
    UnsupportedSampleType,
    /// The reader failed to open or decode the file.
    Read(IqFileError),
}

impl From<IqFileError> for InspectError {
    fn from(error: IqFileError) -> Self {
        Self::Read(error)
    }
}

/// Returns the sample count and the mean of `re^2 + im^2`.
///
/// An empty recording has a mean power of zero.
pub fn inspect(path: impl AsRef<Path>) -> Result<(u64, f64), InspectError> {
    let path = path.as_ref();
    if path.extension().is_none_or(|extension| extension != "cu8") {
        return Err(InspectError::UnsupportedSampleType);
    }
    let mut reader = IqFileReader::open(path, 4096)?;
    let mut block = [Iq32 { re: 0.0, im: 0.0 }; 256];
    let (mut samples, mut energy) = (0_u64, 0.0_f64);
    loop {
        let read = reader.read(block.len(), &mut block)?;
        if read == 0 {
            break;
        }
        for iq in &block[..read] {
            energy += f64::from(iq.re).powi(2) + f64::from(iq.im).powi(2);
        }
        samples += read as u64;
    }
    Ok((samples, energy / samples.max(1) as f64))
}

fn main() -> Result<(), InspectError> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/data/tiny.cu8");
    let (samples, power) = inspect(path)?;
    println!("samples={samples} power={power:.3}");
    Ok(())
}
