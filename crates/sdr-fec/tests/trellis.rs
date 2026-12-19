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
