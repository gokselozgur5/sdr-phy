use sdr_channel::fading::{FractionalPath, RicianChannel};
use sdr_channel::noise::AwgnChannel;
use sdr_channel::phase::PhaseNoise;
use sdr_channel::skew::SampleSkew;
use sdr_dsp::{DspBlock, Iq32};

/// Bit patterns `[re, im]` computed with a separate model of the documented channel.
const GOLDEN: [[u32; 2]; 19] = [
    [0xbf12_b9b8, 0xbf7a_ddbd],
    [0x3f4e_0e66, 0xbdd9_a086],
    [0x3db4_e193, 0xbd8b_f32e],
    [0x3e84_048a, 0x3e02_4506],
    [0x3f01_352c, 0x3eca_afe6],
    [0xbec6_4f30, 0x3e80_43b2],
    [0xbf28_f496, 0xbf05_f5b7],
    [0x3efd_efde, 0x3ee0_f28c],
    [0x3d9f_b09b, 0x3e43_20f9],
    [0x3eb4_ef4e, 0xbdfa_78ea],
    [0x3efb_8cb1, 0x3d8c_a011],
    [0xbedf_277a, 0x3ef3_2250],
    [0xbee6_c701, 0xbea6_c383],
    [0x3f18_a7f5, 0x3de5_d384],
    [0xbe92_d9c7, 0x3e73_a0de],
    [0xbe97_3a37, 0x3eed_3847],
    [0xbe29_45dc, 0x3ec5_4d1f],
    [0xbf48_57eb, 0xbe6e_42ac],
    [0x3e54_9393, 0xbef5_9cff],
];

/// Returns the first index where the bit patterns or the lengths differ.
fn first_mismatch(actual: &[Iq32], expected: &[[u32; 2]]) -> Option<usize> {
    let differs = actual
        .iter()
        .zip(expected)
        .position(|(sample, bits)| [sample.re.to_bits(), sample.im.to_bits()] != *bits);
    differs.or_else(|| (actual.len() != expected.len()).then(|| actual.len().min(expected.len())))
}

fn input() -> [Iq32; 16] {
    std::array::from_fn(|n| Iq32 {
        re: ((n * 7 % 11) as f32 - 4.0) / 8.0,
        im: ((n * 5 % 13) as f32 - 9.0) / 16.0,
    })
}

fn apply(stage: &mut impl DspBlock<In = Iq32, Out = Iq32>, chunk: &[Iq32]) -> Vec<Iq32> {
    let mut output = vec![Iq32::default(); 2 * chunk.len() + 2];
    let written = stage.process(chunk, &mut output).unwrap();
    output.truncate(written);
    output
}

/// Runs fading, phase noise, AWGN and sample skew, cycling through `schedule`.
fn composite(schedule: &[usize]) -> Vec<Iq32> {
    let path = |delay, fraction, power| FractionalPath {
        delay,
        fraction,
        power,
    };
    let paths = [path(0, 0.0, 0.75), path(1, 0.25, 0.25)];
    let mut fading = RicianChannel::new_fractional(11, 3.0, &paths).unwrap();
    let mut phase = PhaseNoise::new(22, 1000.0, 37.0, 0.05).unwrap();
    let mut noise = AwgnChannel::new(33, 0.04).unwrap();
    let mut skew = SampleSkew::new(200_000).unwrap();
    let samples = input();
    let mut rest = &samples[..];
    let mut output = Vec::new();
    for &size in schedule.iter().cycle() {
        if rest.is_empty() {
            break;
        }
        let (chunk, tail) = rest.split_at(size.min(rest.len()));
        rest = tail;
        let faded = apply(&mut fading, chunk);
        let rotated = apply(&mut phase, &faded);
        let noisy = apply(&mut noise, &rotated);
        output.extend(apply(&mut skew, &noisy));
    }
    output
}

#[test]
fn composite_matches_literal_bits_across_chunk_schedules() {
    for schedule in [&[16][..], &[1], &[3, 0, 5, 1, 7]] {
        let output = composite(schedule);
        if let Some(index) = first_mismatch(&output, &GOLDEN) {
            panic!(
                "schedule {schedule:?}: first differing sample {index}: got {:08x?}, expected {:08x?}",
                output.get(index).map(|s| [s.re.to_bits(), s.im.to_bits()]),
                GOLDEN.get(index),
            );
        }
    }
}

#[test]
fn mismatch_report_names_a_later_sample_or_a_length_change() {
    let output = composite(&[16]);
    let mut altered = GOLDEN;
    altered[7][1] ^= 1;
    assert_eq!(first_mismatch(&output, &altered), Some(7));
    assert_eq!(first_mismatch(&output[..18], &GOLDEN), Some(18));
}
