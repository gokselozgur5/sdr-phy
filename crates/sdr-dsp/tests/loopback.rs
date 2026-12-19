use sdr_dsp::{Decimator, DspBlock, Interpolator, Iq32, PhyError, RrcDesign};

const SAMPLES_PER_SYMBOL: usize = 8;
const SPAN: usize = 64;
const CASCADE_DELAY: usize = SPAN * SAMPLES_PER_SYMBOL;

fn matched_loopback(
    symbols: &[Iq32],
    roll_off: f64,
    leading_zeros: usize,
    decimation_factor: usize,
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
    let mut rx = Decimator::new(&taps, decimation_factor)?;
    let mut output = vec![Iq32::default(); rx.output_len(waveform.len())];
    let written = rx.process(waveform, &mut output)?;
    output.truncate(written);
    Ok(output)
}

#[test]
fn single_symbol_preserves_gain_and_flushes_both_filters() -> Result<(), PhyError> {
    let symbol = Iq32 { re: 0.0, im: 1.0 };
    let output = matched_loopback(&[symbol], 0.25, 0, 1)?;
    assert_eq!(output.len(), (1 + 2 * SPAN) * SAMPLES_PER_SYMBOL);
    let (peak_index, _) = output
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.im.abs().total_cmp(&b.im.abs()))
        .expect("impulse response must contain samples");
    eprintln!("roll-off 0.25, measured cascade delay {peak_index} samples");
    assert_eq!(peak_index, CASCADE_DELAY, "input {symbol:?}");
    let center = output[CASCADE_DELAY];
    assert_eq!(center.re, 0.0);
    assert!(
        (center.im - symbol.im).abs() < 1e-5,
        "symbol {symbol:?}, output {center:?}"
    );
    // The final causal sample is the product of the two nonzero endpoint taps.
    assert!(
        output[2 * CASCADE_DELAY].im > 0.0,
        "missing final response to {symbol:?}"
    );
    Ok(())
}

fn distance_squared(a: Iq32, b: Iq32) -> f64 {
    (f64::from(a.re) - f64::from(b.re)).powi(2) + (f64::from(a.im) - f64::from(b.im)).powi(2)
}

fn evm_db(reference: &[Iq32], received: &[Iq32]) -> f64 {
    assert_eq!(reference.len(), received.len());
    let mut error_energy = 0.0;
    let mut reference_energy = 0.0;
    for (index, (&sent, &actual)) in reference.iter().zip(received).enumerate() {
        let error = distance_squared(sent, actual);
        assert!(
            error.is_finite(),
            "symbol {index}, input {sent:?}, output {actual:?}"
        );
        error_energy += error;
        reference_energy += distance_squared(sent, Iq32::default());
    }
    10.0 * (error_energy / reference_energy).log10()
}

#[test]
fn evm_matches_known_complex_error() {
    let reference = [Iq32 { re: 0.0, im: 1.0 }];
    assert_eq!(evm_db(&reference, &reference), f64::NEG_INFINITY);
    let received = [Iq32 { re: 0.5, im: 1.0 }];
    assert!((evm_db(&reference, &received) - 20.0 * 0.5_f64.log10()).abs() < 1e-12);
}

const EVM_LIMIT_DB: f64 = -40.0;
const ROLL_OFFS: [f64; 2] = [0.25, 0.35];

fn seeded_symbols() -> [Iq32; 256] {
    let mut state = 0x4d59_5df4_u32;
    let scale = std::f32::consts::FRAC_1_SQRT_2;
    let levels = [-scale, scale];
    std::array::from_fn(|_| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        Iq32 {
            re: levels[(state >> 31) as usize],
            im: levels[((state >> 30) & 1) as usize],
        }
    })
}

#[test]
fn aligned_loopback_meets_evm_limit() -> Result<(), PhyError> {
    let symbols = seeded_symbols();
    let start = CASCADE_DELAY / SAMPLES_PER_SYMBOL;
    for roll_off in ROLL_OFFS {
        let aligned = matched_loopback(&symbols, roll_off, 0, SAMPLES_PER_SYMBOL)?;
        let received = &aligned[start..start + symbols.len()];
        let evm = evm_db(&symbols, received);
        eprintln!(
            "roll-off {roll_off}, expected delay {CASCADE_DELAY} samples, RMS EVM {evm:.2} dB"
        );
        if evm >= EVM_LIMIT_DB {
            let first = symbols
                .iter()
                .zip(received)
                .position(|(&sent, &actual)| {
                    distance_squared(sent, actual) >= 1e-4 * distance_squared(sent, Iq32::default())
                })
                .expect("aggregate EVM exceeds the limit");
            panic!(
                "roll-off {roll_off}, RMS EVM {evm:.2} dB, first symbol above limit at {first}, input {:?}, output {:?}",
                symbols[first], received[first]
            );
        }
    }
    Ok(())
}

#[test]
fn one_sample_early_degrades_loopback_evm() -> Result<(), PhyError> {
    let symbols = seeded_symbols();
    let start = CASCADE_DELAY / SAMPLES_PER_SYMBOL;
    let window = start..start + symbols.len();
    for roll_off in ROLL_OFFS {
        let aligned = matched_loopback(&symbols, roll_off, 0, SAMPLES_PER_SYMBOL)?;
        // A leading zero makes each retained index sample the waveform one sample early.
        let early = matched_loopback(&symbols, roll_off, 1, SAMPLES_PER_SYMBOL)?;
        let aligned_evm = evm_db(&symbols, &aligned[window.clone()]);
        let early_evm = evm_db(&symbols, &early[window.clone()]);
        eprintln!(
            "roll-off {roll_off}, expected delay {CASCADE_DELAY} samples, RMS EVM aligned {aligned_evm:.2} dB, one sample early {early_evm:.2} dB"
        );
        assert!(
            early_evm > aligned_evm,
            "roll-off {roll_off}, RMS EVM should increase from {aligned_evm:.2} dB with a one-sample offset, got {early_evm:.2} dB"
        );
    }
    Ok(())
}
