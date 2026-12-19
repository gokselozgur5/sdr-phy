//! Host allocation measurements for the steady-state DSP pipeline.
//!
//! Run with `--nocapture` to retain the workload and allocation counts.
//! Record `rustc -vV` for the compiler used to build the test and the target
//! triple (the host triple for a native build) alongside that output.

#![forbid(unsafe_code)]

use allocation_counter::measure;
use sdr_dsp::{Decimator, DspBlock, Fir, Interpolator, Iq32, NcoMixer, PhyError};
use std::hint::black_box;

#[test]
fn counter_detects_allocation() {
    let _ = measure(|| {});
    let control = measure(|| {
        let samples = vec![black_box(1.0_f32); 128];
        black_box(samples.as_slice());
        drop(samples);
    });

    assert!(control.count_total > 0, "{control:?}");
    assert!(control.bytes_total > 0, "{control:?}");
    assert_eq!(control.count_current, 0, "{control:?}");
}

#[test]
fn steady_state_pipeline_uses_no_heap() -> Result<(), PhyError> {
    const BLOCK_LEN: usize = 129;
    const WARM_UP: usize = 8;
    const BLOCKS: usize = 256;

    let input: [Iq32; BLOCK_LEN] = std::array::from_fn(|index| Iq32 {
        re: (index % 17) as f32 / 17.0,
        im: (index % 13) as f32 / -13.0,
    });
    let taps = [0.0625, 0.25, 0.375, 0.25, 0.0625];
    let mut mixer = NcoMixer::new(48_000.0, 3_000.0)?;
    let mut fir = Fir::new(&taps)?;
    let mut interpolator = Interpolator::new(&taps, 3)?;
    let mut decimator = Decimator::new(&taps, 2)?;
    let mut mixed = [Iq32::default(); BLOCK_LEN];
    let mut filtered = [Iq32::default(); BLOCK_LEN];
    let mut interpolated = [Iq32::default(); BLOCK_LEN * 3];
    let mut output = [Iq32::default(); (BLOCK_LEN * 3).div_ceil(2)];

    let mut process_block = || -> Result<(), PhyError> {
        let mixed_len = mixer.process(black_box(&input), &mut mixed)?;
        let filtered_len = fir.process(&mixed[..mixed_len], &mut filtered)?;
        let up_len = interpolator.process(&filtered[..filtered_len], &mut interpolated)?;
        let down_len = decimator.process(&interpolated[..up_len], &mut output)?;
        black_box(&output[..down_len]);
        Ok(())
    };

    for _ in 0..WARM_UP {
        process_block()?;
    }
    let _ = measure(|| {});
    let mut result = Ok(());
    let stats = measure(|| {
        result = (0..BLOCKS).try_for_each(|_| process_block());
    });
    result?;

    eprintln!(
        "Mixer at 48 kHz with a 3 kHz offset, 5-tap FIR and rate conversion by 3/2. \
         Warm-up: {WARM_UP} blocks. Measured: {BLOCKS} blocks of {BLOCK_LEN} IQ samples. {stats:?}"
    );
    assert_eq!(stats.count_total, 0, "{stats:?}");
    assert_eq!(stats.count_current, 0, "{stats:?}");
    Ok(())
}

#[test]
fn counter_detects_release_of_existing_allocation() {
    let _ = measure(|| {});
    let samples = black_box(Box::new(1_u32));
    let control = measure(move || drop(samples));

    assert_eq!(control.count_total, 0, "{control:?}");
    assert_eq!(control.count_current, -1, "{control:?}");
    assert_eq!(control.bytes_current, -4, "{control:?}");
}
