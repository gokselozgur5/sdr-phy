use sdr_dsp::{Decimator, Iq32, MixerDecimator, NcoMixer, PhyError};

fn chain() -> MixerDecimator {
    let mixer = NcoMixer::new(1000.0, 130.0).unwrap();
    let decimator = Decimator::new(&[0.5, 0.3, -0.2], 4).unwrap();
    MixerDecimator::new(mixer, decimator)
}

fn input() -> [Iq32; 11] {
    std::array::from_fn(|index| Iq32 {
        re: index as f32 + 1.0,
        im: 0.5 - index as f32,
    })
}

fn bits(samples: &[Iq32]) -> Vec<(u32, u32)> {
    let pair = |s: &Iq32| (s.re.to_bits(), s.im.to_bits());
    samples.iter().map(pair).collect()
}

#[test]
fn predicts_from_the_partial_phase_and_rejects_before_either_block_runs() {
    let (input, mut chain, mut fresh) = (input(), chain(), chain());
    let mut scratch = [Iq32::default(); 6];
    let (mut got, mut want) = ([Iq32::default(); 2], [Iq32::default(); 2]);
    assert_eq!(chain.process(&input[..5], &mut scratch, &mut got), Ok(2));
    assert_eq!(fresh.process(&input[..5], &mut scratch, &mut want), Ok(2));
    assert_eq!(chain.output_len(6), 1);
    let short = PhyError::BufferTooSmall {
        required: 1,
        provided: 0,
    };
    let rejected = chain.process(&input[5..], &mut scratch, &mut []);
    assert_eq!(rejected, Err(short));
    assert_eq!(chain.process(&input[5..], &mut scratch, &mut got), Ok(1));
    assert_eq!(fresh.process(&input[5..], &mut scratch, &mut want), Ok(1));
    assert_eq!(bits(&got[..1]), bits(&want[..1]));
}

#[test]
fn short_scratch_is_atomic_and_reset_restarts_both_blocks() {
    let (input, mut chain, mut fresh) = (input(), chain(), chain());
    let mut scratch = [Iq32::default(); 6];
    let (mut got, mut want) = ([Iq32::default(); 2], [Iq32::default(); 2]);
    let short = PhyError::BufferTooSmall {
        required: 5,
        provided: 4,
    };
    let rejected = chain.process(&input[..5], &mut scratch[..4], &mut got);
    assert_eq!(rejected, Err(short));
    assert_eq!(chain.process(&input[..5], &mut scratch, &mut got), Ok(2));
    assert_eq!(fresh.process(&input[..5], &mut scratch, &mut want), Ok(2));
    assert_eq!(bits(&got), bits(&want));
    chain.reset();
    assert_eq!(chain.process(&input[..5], &mut scratch, &mut got), Ok(2));
    assert_eq!(bits(&got), bits(&want));
}
