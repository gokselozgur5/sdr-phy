use sdr_channel::random::RandomSource;

#[test]
fn seeded_streams_match_reference_words_when_interleaved() {
    let seeds = [0, 1, 0x5344_525f_5048_5931];
    let expected = [
        [
            0x99ec_5f36_cb75_f2b4,
            0xbf6e_1f78_4956_452a,
            0x1a5f_849d_4933_e6e0,
        ],
        [
            0xb3f2_af6d_0fc7_10c5,
            0x853b_5596_4736_4cea,
            0x92f8_9756_082a_4514,
        ],
        [
            0x5ab3_b271_4779_e272,
            0x050e_4d85_9485_4e76,
            0x8bd2_9f26_82bf_020c,
        ],
    ];
    let mut sources = seeds.map(RandomSource::new);
    for word_index in 0..3 {
        for ((source, words), seed) in sources.iter_mut().zip(&expected).zip(seeds) {
            assert_eq!(source.next_u64(), words[word_index], "seed {seed}");
        }
    }
}

#[test]
fn chunking_and_reset_replay_the_same_stream() {
    let mut source = RandomSource::new(u64::MAX);
    let mut whole = [0; 17];
    assert_eq!(source.fill(whole.len(), &mut whole), Ok(17));

    source.reset();
    let mut chunked = [0; 17];
    let (prefix, suffix) = chunked.split_at_mut(5);
    assert_eq!(source.fill(prefix.len(), prefix), Ok(5));
    assert_eq!(source.fill(0, &mut []), Ok(0));
    assert_eq!(source.fill(suffix.len(), suffix), Ok(12));
    assert_eq!(chunked, whole);
}

#[test]
fn buffer_requests_preserve_unwritten_output_and_stream_position() {
    let mut source = RandomSource::new(0);
    let mut reference = RandomSource::new(0);
    let mut output = [u64::MAX; 2];

    assert_eq!(source.next_u64(), reference.next_u64());
    assert_eq!(
        source.fill(usize::MAX, &mut output),
        Err(sdr_dsp::PhyError::BufferTooSmall {
            required: usize::MAX,
            provided: 2,
        })
    );
    assert_eq!(source.fill(0, &mut output), Ok(0));
    assert_eq!(output, [u64::MAX; 2]);
    assert_eq!(source.fill(1, &mut output), Ok(1));
    assert_eq!(output, [reference.next_u64(), u64::MAX]);
    assert_eq!(source.next_u64(), reference.next_u64());
}
