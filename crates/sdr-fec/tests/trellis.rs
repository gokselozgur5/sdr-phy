use sdr_fec::{ViterbiTrellis, TRELLIS_STATES};

fn parity(word: usize, time: usize, delays: &[usize]) -> i32 {
    delays
        .iter()
        .filter_map(|&delay| time.checked_sub(delay))
        .fold(0, |bit, index| bit ^ ((word >> index) & 1) as i32)
}

#[test]
fn survivors_match_exhaustive_noisy_paths() {
    let noisy = [[-7, 4], [0, 6], [3, -5], [-4, -8], [9, 0], [8, 2], [1, -7]];
    let mut trellis = ViterbiTrellis::new();
    for len in 1..=noisy.len() {
        let mut best = [None; TRELLIS_STATES];
        for word in 0..1 << len {
            let mut state = 0;
            let mut predecessor = 0;
            let mut cost = 0;
            for (time, &[first, second]) in noisy[..len].iter().enumerate() {
                let a = parity(word, time, &[0, 1, 2, 3, 6]);
                let b = parity(word, time, &[0, 2, 3, 5, 6]);
                cost += (-(2 * a - 1) * i32::from(first)).max(0)
                    + (-(2 * b - 1) * i32::from(second)).max(0);
                predecessor = state;
                state = (state >> 1) | (((word >> time) & 1) << 5);
            }
            let candidate = (cost, predecessor);
            if best[state].is_none_or(|previous| candidate < previous) {
                best[state] = Some(candidate);
            }
        }
        let minimum = best.iter().flatten().min().unwrap().0;
        assert_eq!(
            trellis.step(noisy[len - 1]),
            best.map(|entry| entry.map(|(_, predecessor)| predecessor as u8))
        );
        assert_eq!(
            *trellis.metrics(),
            best.map(|entry| entry.map(|(cost, _)| (cost - minimum) as u16))
        );
    }
}

#[test]
fn extreme_stream_costs_stay_bounded() {
    let mut trellis = ViterbiTrellis::new();
    let mut noise = 1u32;
    for time in 0..4096 {
        let soft = [(); 2].map(|()| {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if noise >> 31 == 0 {
                i8::MIN
            } else {
                i8::MAX
            }
        });
        trellis.step(soft);
        let metrics = trellis.metrics();
        assert_eq!(metrics.iter().flatten().min(), Some(&0));
        assert!(metrics.iter().flatten().all(|&cost| cost <= 6 * 256));
        if time >= 5 {
            assert!(metrics.iter().all(Option::is_some));
        }
    }
}

#[test]
fn neutral_samples_choose_the_smaller_reachable_predecessor() {
    let mut trellis = ViterbiTrellis::new();
    let first = trellis.step([0, 0]);
    assert_eq!(first[0], Some(0));
    assert_eq!(first[32], Some(0));
    assert_eq!(first.iter().flatten().count(), 2);
    for _ in 1..6 {
        trellis.step([0, 0]);
    }
    let survivors = trellis.step([0, 0]);
    for (destination, survivor) in survivors.into_iter().enumerate() {
        assert_eq!(survivor, Some(((destination & 31) << 1) as u8));
    }
    assert_eq!(*trellis.metrics(), [Some(0); TRELLIS_STATES]);
}

#[test]
fn rejected_batches_preserve_state_and_output_for_retry() {
    use sdr_dsp::PhyError;

    let mut trellis = ViterbiTrellis::new();
    trellis.step([12, -5]);
    let mut reference = trellis.clone();
    let sentinel = [Some(63); TRELLIS_STATES];
    let mut output = [sentinel; 3];
    let input = [-9, -7, 5, -2];

    assert!(matches!(
        trellis.advance(&input[..3], &mut output),
        Err(PhyError::InvalidParameter("soft input length"))
    ));
    assert!(matches!(
        trellis.advance(&input, &mut output[..1]),
        Err(PhyError::BufferTooSmall {
            required: 2,
            provided: 1
        })
    ));
    assert!(matches!(trellis.advance(&[], &mut output), Ok(0)));
    assert_eq!(output, [sentinel; 3]);
    assert_eq!(trellis.metrics(), reference.metrics());

    let first = reference.step([-9, -7]);
    let second = reference.step([5, -2]);
    assert!(matches!(trellis.advance(&input, &mut output), Ok(2)));
    assert_eq!(output, [first, second, sentinel]);
    assert_eq!(trellis.metrics(), reference.metrics());
}
