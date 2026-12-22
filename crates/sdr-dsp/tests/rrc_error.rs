use sdr_dsp::RrcDesign;

#[test]
fn taps_match_normalized_references_around_singularities() {
    let samples_per_symbol = 1024;
    // 75-digit evaluations of the RRC formula, using analytic limits at
    // zero and +1/(4 * roll_off), normalized over the two-symbol window.
    let cases = [
        (
            0.25_f64,
            1024,
            [
                0.03422743848623066_f64,
                0.03422737493211975,
                -0.002058085698094326,
            ],
        ),
        (
            0.5_f64,
            512,
            [
                0.03590124478972758_f64,
                0.03590116262337228,
                0.01827667126737668,
            ],
        ),
    ];

    for (roll_off, singular_offset, expected) in cases {
        let bits = roll_off.to_bits();
        // Adjacent roll-offs move both outer singularities across fixed taps.
        for adjacent in [bits - 1, bits, bits + 1].map(f64::from_bits) {
            let design = RrcDesign::new(adjacent, samples_per_symbol, 2).unwrap();
            let mut taps = vec![f32::NAN; design.tap_count()];
            design.write_taps(&mut taps).unwrap();
            assert!(taps.iter().eq(taps.iter().rev()), "roll-off {adjacent:?}");

            let center = design.group_delay();
            // Symmetry covers the negative side, including the tap before zero.
            for (offset, reference) in [0, 1, singular_offset].into_iter().zip(expected) {
                let actual = f64::from(taps[center + offset]);
                let tolerance = reference.abs() * f64::from(f32::EPSILON);
                assert!(
                    (actual - reference).abs() <= tolerance,
                    "roll-off {adjacent:?}, offset {offset}: {actual} vs {reference}"
                );
            }
        }
    }
}
