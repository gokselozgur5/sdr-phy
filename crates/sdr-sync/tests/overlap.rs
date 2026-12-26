use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::preamble::{PreambleDetector, PreamblePeak};

const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };
const I: Iq32 = Iq32 { re: 0.0, im: 1.0 };
const REFERENCE: [Iq32; 4] = [ONE, I, ONE, ONE];
const STREAM: [Iq32; 6] = [ONE, I, ONE, I, ONE, ONE];
const THRESHOLD: f64 = 0.9;
const SENTINEL: PreamblePeak = PreamblePeak {
    start: u64::MAX,
    score: 0.0,
};

/// Brute-force normalized correlation, independent of the detector.
fn oracle(start: usize) -> f64 {
    let (mut re, mut im, mut reference, mut window) = (0.0, 0.0, 0.0, 0.0);
    for (r, x) in REFERENCE.iter().zip(&STREAM[start..start + 4]) {
        let (a, b) = (f64::from(r.re), f64::from(r.im));
        let (c, d) = (f64::from(x.re), f64::from(x.im));
        re += a * c + b * d;
        im += a * d - b * c;
        reference += a * a + b * b;
        window += c * c + d * d;
    }
    f64::hypot(re, im) / f64::sqrt(reference * window)
}

/// Feeds each chunk in order and returns every peak the detector emits.
fn detect(chunks: &[&[Iq32]]) -> Vec<PreamblePeak> {
    let mut detector = PreambleDetector::new(&REFERENCE, THRESHOLD).unwrap();
    let mut peaks = Vec::new();
    for chunk in chunks {
        let mut output = [SENTINEL; 2];
        let written = detector.process(chunk, &mut output).unwrap();
        peaks.extend_from_slice(&output[..written]);
    }
    peaks
}

#[test]
fn finds_burst_inside_rejected_candidate_span() {
    assert!((oracle(0) - 10.0_f64.sqrt() / 4.0).abs() <= 1e-12);
    assert!(oracle(0) < THRESHOLD && oracle(1) < THRESHOLD);
    assert!((oracle(2) - 1.0).abs() <= 1e-12);

    let peaks = detect(&[&STREAM]);
    assert_eq!(peaks.len(), 1, "{peaks:?}");
    assert_eq!(peaks[0].start, 2);
    assert!((peaks[0].score - oracle(2)).abs() <= 1e-12);
}

#[test]
fn keeps_overlapped_burst_at_every_chunk_split() {
    for cut in 1..STREAM.len() {
        let (head, tail) = STREAM.split_at(cut);
        let peaks = detect(&[head, tail]);
        assert_eq!(peaks.len(), 1, "cut {cut}: {peaks:?}");
        assert_eq!(peaks[0].start, 2, "cut {cut}");
        assert!((peaks[0].score - oracle(2)).abs() <= 1e-12, "cut {cut}");
    }
}
