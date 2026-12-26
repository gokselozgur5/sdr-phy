use sdr_dsp::PhyError;
use sdr_fec::SparseParity;

const ROWS: [[u8; 7]; 3] = [
    [1, 0, 1, 0, 1, 0, 1],
    [0, 1, 1, 0, 0, 1, 1],
    [0, 0, 0, 1, 1, 1, 1],
];

fn hamming_edges() -> Vec<(usize, usize)> {
    let cells = (0..3).flat_map(|c| (0..7).map(move |v| (c, v)));
    cells.filter(|&(c, v)| ROWS[c][v] == 1).collect()
}

fn dense(word: &[u8; 7]) -> [u8; 3] {
    ROWS.map(|row| row.iter().zip(word).fold(0, |acc, (h, b)| acc ^ (h & b)))
}

#[test]
fn syndrome_matches_the_dense_product() {
    let edges = hamming_edges();
    let mut storage = [(0, 0); 12];
    let graph = SparseParity::new(3, 7, &edges, &mut storage).unwrap();
    let mut word = [1, 1, 1, 0, 0, 0, 0];
    let mut syndrome = [9; 4];
    assert_eq!(graph.syndrome(&word, &mut syndrome), Ok(3));
    assert_eq!(syndrome, [0, 0, 0, 9]);
    word[2] ^= 1;
    assert_eq!(graph.syndrome(&word, &mut syndrome), Ok(3));
    assert_eq!(syndrome[..3], [1, 1, 0]);
    assert_eq!(syndrome[..3], dense(&word));
}
