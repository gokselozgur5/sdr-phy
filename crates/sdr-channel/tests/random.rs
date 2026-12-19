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
