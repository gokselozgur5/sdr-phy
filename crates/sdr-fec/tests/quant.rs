use sdr_dsp::PhyError;
use sdr_fec::{quantize_likelihood, quantize_likelihoods, ViterbiTrellis, SOFT_BIT_SCALE};

fn scalar_quantizer(llr: f32) -> i8 {
    (-4.0 * llr).round().clamp(-127.0, 127.0) as i8
}

#[test]
fn batch_matches_scalar_sign_saturation_and_zero_at_every_position() {
    assert_eq!(SOFT_BIT_SCALE, 4.0);
    // Two-bit and four-bit groups cover every constellation bit position.
    let llrs = [
        0.0, -0.0, 0.1, -0.1, 2.0, -2.0, 31.75, -31.75, 40.0, -40.0, 1.0e6, -1.0e6, 0.125, -0.125,
        8.0, -8.0,
    ];
    let mut output = [99; 17];
    assert_eq!(quantize_likelihoods(&llrs, &mut output), Ok(llrs.len()));
    for (index, &llr) in llrs.iter().enumerate() {
        let expected = scalar_quantizer(llr);
        assert_eq!(quantize_likelihood(llr), Ok(expected), "scalar {index}");
        assert_eq!(output[index], expected, "batch {index}");
        assert_eq!(output[index].signum(), expected.signum());
    }
    assert_eq!([output[0], output[1], output[2], output[3]], [0, 0, 0, 0]);
    assert_eq!([output[4], output[5]], [-8, 8]);
    assert_eq!(
        [output[8], output[9], output[10], output[11]],
        [-127, 127, -127, 127]
    );
    assert_eq!(output[16], 99);
}

#[test]
fn saturated_traces_keep_finite_metrics_and_reject_nonfinite_likelihoods() {
    let mut soft = [0; 2];
    assert_eq!(quantize_likelihoods(&[80.0, -80.0], &mut soft), Ok(2));
    assert_eq!(soft, [-127, 127]);
    let mut trellis = ViterbiTrellis::new();
    for _ in 0..4096 {
        trellis.step(soft);
        let metrics = trellis.metrics();
        assert_eq!(metrics.iter().flatten().min(), Some(&0));
        assert!(metrics.iter().flatten().all(|&cost| cost <= 6 * 256));
    }
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            quantize_likelihood(bad),
            Err(PhyError::InvalidParameter("likelihood"))
        );
        let mut output = [7; 2];
        assert_eq!(
            quantize_likelihoods(&[1.0, bad], &mut output),
            Err(PhyError::InvalidParameter("likelihood"))
        );
        assert_eq!(output, [7, 7]);
    }
}

#[test]
fn short_output_preserves_buffer_for_retry() {
    let mut output = [3; 1];
    assert_eq!(
        quantize_likelihoods(&[2.0, -2.0], &mut output),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1
        })
    );
    assert_eq!(output, [3]);
    let mut retry = [3; 2];
    assert_eq!(quantize_likelihoods(&[2.0, -2.0], &mut retry), Ok(2));
    assert_eq!(retry, [-8, 8]);
}
