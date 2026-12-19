use std::f64::consts::TAU;

// The matched cascade magnitude is the squared magnitude of one stage.
fn cascade_gain(taps: &[f32], cycles_per_sample: f64) -> f64 {
    let mut real = 0.0;
    let mut imaginary = 0.0;
    for (index, &tap) in taps.iter().enumerate() {
        let (sin, cos) = (-TAU * cycles_per_sample * index as f64).sin_cos();
        real += f64::from(tap) * cos;
        imaginary += f64::from(tap) * sin;
    }
    real * real + imaginary * imaginary
}

#[test]
fn complex_response_matches_two_tap_analytic_cascade() {
    // H(f) = 1 - exp(-i 2 pi f).
    let taps = [1.0, -1.0];
    for (frequency, expected) in [(0.0, 0.0), (0.25, 2.0), (0.5, 4.0)] {
        let actual = cascade_gain(&taps, frequency);
        assert!(
            (actual - expected).abs() < 1e-12,
            "frequency {frequency} cycles/sample: expected {expected}, got {actual}"
        );
    }
}

#[test]
fn rrc_cascade_meets_passband_and_first_sidelobe_limits() -> Result<(), sdr_dsp::PhyError> {
    const SAMPLES_PER_SYMBOL: usize = 8;
    // Allow for truncation at the ideal band edges with unwindowed taps.
    const SPAN: usize = 64;
    const STEPS: usize = 16_384;

    for roll_off in [0.25, 0.35] {
        let design = sdr_dsp::RrcDesign::new(roll_off, SAMPLES_PER_SYMBOL, SPAN)?;
        let mut taps = vec![f32::NAN; design.tap_count()];
        design.write_taps(&mut taps)?;
        let dc = cascade_gain(&taps, 0.0);
        assert!(
            dc.is_finite() && dc > 0.0,
            "roll-off {roll_off}, span {SPAN}: invalid DC cascade gain {dc}"
        );

        // README band edges in cycles per symbol, inclusive at both ends.
        let pass_edge = (1.0 - roll_off) / 2.0;
        let stop_edge = (1.0 + roll_off) / 2.0;
        let nyquist = SAMPLES_PER_SYMBOL as f64 / 2.0;
        let sweep = |start, end| {
            (0..=STEPS).map(move |i| start + (end - start) * (i as f64 / STEPS as f64))
        };
        let measure = |frequency: f64| {
            let gain = cascade_gain(&taps, frequency / SAMPLES_PER_SYMBOL as f64);
            assert!(
                gain.is_finite(),
                "roll-off {roll_off}, frequency {frequency}: {gain}"
            );
            (frequency, 20.0 * (gain / dc).log10())
        };

        let passband: Vec<_> = sweep(0.0, pass_edge).map(measure).collect();
        let min = passband.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let max = passband.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let stopband: Vec<_> = sweep(stop_edge, nyquist).map(measure).collect();
        let sidelobe = stopband
            .windows(3)
            .find(|w| w[1].1 > w[0].1 && w[1].1 >= w[2].1)
            .map(|w| w[1])
            .unwrap_or_else(|| panic!("roll-off {roll_off}: no first stopband sidelobe found"));
        let ripple = max.1 - min.1;
        let rejection = -sidelobe.1;
        let report = format!(
            "roll-off {roll_off}, span {SPAN}: min {min:?}, max {max:?}, first sidelobe {sidelobe:?} (cycles/symbol, dB relative to DC)"
        );
        eprintln!("{report}");
        assert!(ripple < 0.05, "{report}, ripple {ripple:.6} dB");
        assert!(rejection > 50.0, "{report}, rejection {rejection:.6} dB");
    }
    Ok(())
}
