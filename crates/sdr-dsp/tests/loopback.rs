use sdr_dsp::{Decimator, DspBlock, Interpolator, Iq32, PhyError, RrcDesign};

const SAMPLES_PER_SYMBOL: usize = 8;
const SPAN: usize = 64;
const CASCADE_DELAY: usize = SPAN * SAMPLES_PER_SYMBOL;

fn matched_loopback(
    symbols: &[Iq32],
    roll_off: f64,
    leading_zeros: usize,
) -> Result<Vec<Iq32>, PhyError> {
    let design = RrcDesign::new(roll_off, SAMPLES_PER_SYMBOL, SPAN)?;
    let mut taps = vec![0.0; design.tap_count()];
    design.write_taps(&mut taps)?;

    // Each filter has SPAN symbols of support beyond its first tap.
    let mut input = symbols.to_vec();
    input.resize(symbols.len() + 2 * SPAN, Iq32::default());
    let mut tx = Interpolator::new(&taps, SAMPLES_PER_SYMBOL)?;
    let mut waveform = vec![Iq32::default(); leading_zeros + tx.output_len(input.len())?];
    let written = tx.process(&input, &mut waveform[leading_zeros..])?;

    let waveform = &waveform[..leading_zeros + written];
    let mut rx = Decimator::new(&taps, SAMPLES_PER_SYMBOL)?;
    let mut output = vec![Iq32::default(); rx.output_len(waveform.len())];
    let written = rx.process(waveform, &mut output)?;
    output.truncate(written);
    Ok(output)
}

#[test]
fn single_symbol_preserves_gain_and_flushes_both_filters() -> Result<(), PhyError> {
    let symbol = Iq32 { re: 0.0, im: 1.0 };
    let output = matched_loopback(&[symbol], 0.25, 0)?;
    assert_eq!(output.len(), 1 + 2 * SPAN);
    let center = output[CASCADE_DELAY / SAMPLES_PER_SYMBOL];
    assert_eq!(center.re, 0.0);
    assert!(
        (center.im - symbol.im).abs() < 1e-5,
        "symbol {symbol:?}, output {center:?}"
    );
    // The final causal sample is the product of the two nonzero endpoint taps.
    assert!(
        output[2 * SPAN].im > 0.0,
        "missing final response to {symbol:?}"
    );
    Ok(())
}
