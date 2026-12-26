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

fn rejected(edges: &[(usize, usize)], capacity: usize, error: PhyError) {
    let mut storage = vec![(8, 8); capacity];
    let result = SparseParity::new(3, 7, edges, &mut storage);
    assert_eq!(result.err(), Some(error));
    assert!(storage.iter().all(|&edge| edge == (8, 8)));
}

#[test]
fn construction_rejects_invalid_graphs_without_writing() {
    let mut edges = hamming_edges();
    let short = PhyError::BufferTooSmall {
        required: 12,
        provided: 11,
    };
    rejected(&edges, 11, short);
    edges.push((0, 0));
    rejected(&edges, 13, PhyError::InvalidParameter("duplicate edge"));
    edges[12] = (0, 7);
    rejected(&edges, 13, PhyError::InvalidParameter("variable index"));
    edges[12] = (3, 0);
    rejected(&edges, 13, PhyError::InvalidParameter("check index"));
}

#[test]
fn syndrome_errors_leave_output_untouched() {
    let edges = hamming_edges();
    let mut storage = [(0, 0); 12];
    let graph = SparseParity::new(3, 7, &edges, &mut storage).unwrap();
    let mut output = [9; 3];
    let short = PhyError::BufferTooSmall {
        required: 3,
        provided: 2,
    };
    assert_eq!(graph.syndrome(&[0; 7], &mut output[..2]), Err(short));
    let length = Err(PhyError::InvalidParameter("block length"));
    assert_eq!(graph.syndrome(&[0; 6], &mut output), length);
    let value = Err(PhyError::InvalidParameter("hard bit value"));
    assert_eq!(graph.syndrome(&[0, 0, 0, 0, 0, 0, 2], &mut output), value);
    assert_eq!(output, [9; 3]);
}
