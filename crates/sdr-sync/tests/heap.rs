use allocation_counter::measure;
use sdr_dsp::{DspBlock, Iq32};
use sdr_sync::acquisition::{GardnerAcquisition, LinearSymbolClock};
use sdr_sync::carrier::{CostasGains, CostasLoop, Psk};
use sdr_sync::farrow::CubicFarrow;
use sdr_sync::gain::RmsGain;
use sdr_sync::gardner::GardnerTiming;
use sdr_sync::mueller::{MuellerMullerDetector, MuellerMullerTiming};
use sdr_sync::preamble::{PreambleDetector, PreamblePeak};
use std::hint::black_box;

const ONE: Iq32 = Iq32 { re: 1.0, im: 0.0 };

/// Runs `call` once to warm up, then requires the next run to leave the heap alone.
fn steady<T>(block: &str, mut call: impl FnMut() -> T) -> T {
    black_box(call());
    let mut result = None;
    let heap = measure(|| result = Some(black_box(call())));
    assert_eq!((heap.count_total, heap.count_current), (0, 0), "{block}");
    result.expect("measured call ran")
}

fn preamble() {
    let mut detector = PreambleDetector::new(&[ONE; 8], 0.5).unwrap();
    let (quiet, loud) = ([Iq32::default(); 32], [ONE; 32]);
    let mut peaks = [PreamblePeak {
        start: 0,
        score: 0.0,
    }];
    let mut inputs = [&quiet, &loud].into_iter();
    let written = steady("PreambleDetector::process", || {
        let input = inputs.next().unwrap();
        detector.process(black_box(input), &mut peaks)
    });
    assert_eq!(written, Ok(1));
}

fn steady_process<B: DspBlock<In = Iq32, Out = Iq32>>(name: &str, mut block: B) {
    let (input, mut output) = ([ONE; 32], [ONE; 32]);
    let written = steady(name, || block.process(black_box(&input), &mut output));
    assert!(written.is_ok(), "{name}: {written:?}");
}

fn carrier_gain_and_farrow() {
    let gains = CostasGains::new(0.1, 0.01, 0.5).unwrap();
    let carrier = CostasLoop::new(Psk::Qpsk, gains);
    steady_process("CostasLoop::process", carrier);
    let gain = RmsGain::new(1.0, [0.1, 10.0], 0.1).unwrap();
    steady_process("RmsGain::process", gain);
    let farrow = || CubicFarrow::new(0.5).unwrap();
    steady_process("CubicFarrow::process", farrow());
    let mut pushed = farrow();
    (0..3).for_each(|_| assert_eq!(pushed.push(ONE), None));
    let out = steady("CubicFarrow::push", || pushed.push(black_box(ONE)));
    assert!(out.is_some());
}

fn gardner_timing_and_acquisition() {
    let timing = || GardnerTiming::new(0.25, 0.01).unwrap();
    steady_process("GardnerTiming::process", timing());
    let mut pushed = timing();
    (0..8).for_each(|_| {
        black_box(pushed.push(ONE));
    });
    let symbols = steady("GardnerTiming::push", || {
        [ONE; 4].map(|sample| pushed.push(black_box(sample)))
    });
    assert!(symbols.iter().any(Option::is_some));

    let acquisition = || GardnerAcquisition::new(0.01, 4, 0.01, 0.001).unwrap();
    let mut block = acquisition();
    let (input, mut positions) = ([ONE; 32], [0.0; 32]);
    let written = steady("GardnerAcquisition::process", || {
        block.process(black_box(&input), &mut positions)
    });
    assert!(matches!(written, Ok(1..)), "{written:?}");
    let mut pushed = acquisition();
    (0..16).for_each(|_| {
        black_box(pushed.push(ONE));
    });
    let centers = steady("GardnerAcquisition::push", || {
        [ONE; 4].map(|sample| pushed.push(black_box(sample)))
    });
    assert!(centers.iter().any(Option::is_some));
}

fn mueller_and_symbol_clock() {
    let mut detector = MuellerMullerDetector::default();
    let error = steady("MuellerMullerDetector::push", || {
        detector.push(black_box(ONE), ONE)
    });
    assert!(error.is_finite());

    let mut timing = MuellerMullerTiming::new(0.1, 0.01).unwrap();
    let advance = steady("MuellerMullerTiming::push", || {
        timing.push(black_box(ONE), ONE)
    });
    assert!(advance > 0);
    let (pairs, mut positions) = ([(ONE, ONE); 32], [(0, 0.0); 32]);
    let written = steady("MuellerMullerTiming::process", || {
        timing.process(black_box(&pairs), &mut positions)
    });
    assert_eq!(written, Ok(32));

    let mut clock = LinearSymbolClock::default();
    let mut position = 0.0;
    let fitted = steady("LinearSymbolClock::push", || {
        position += 2.0;
        clock.push(black_box(position))
    });
    assert_eq!(fitted, Ok(()));
}

#[test]
fn steady_state_sync_uses_no_heap() {
    let _ = measure(|| {});
    let control = measure(|| {
        let mut fresh = black_box(Vec::new());
        fresh.push(black_box(ONE));
        black_box(fresh);
    });
    assert_ne!(control.count_total, 0, "the counter must see a fresh Vec");
    preamble();
    carrier_gain_and_farrow();
    gardner_timing_and_acquisition();
    mueller_and_symbol_clock();
}
