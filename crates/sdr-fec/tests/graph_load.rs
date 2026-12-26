use sdr_dsp::PhyError;
use sdr_fec::SparseParity;

const DENSE: [[u8; 2]; 2] = [[1, 1], [0, 1]];

#[test]
fn unequal_degrees_match_the_dense_product() {
    let mut storage = [(0, 0); 3];
    let graph = SparseParity::from_degrees(2, &[2, 1], &[0, 1, 1], &mut storage).unwrap();
    for (bits, expected) in [([1, 0], [1, 0]), ([0, 1], [1, 1])] {
        let dense = DENSE.map(|row| row[0] & bits[0] ^ row[1] & bits[1]);
        let mut syndrome = [9; 2];
        assert_eq!(graph.syndrome(&bits, &mut syndrome), Ok(2));
        assert_eq!(syndrome, expected);
        assert_eq!(syndrome, dense);
    }
}

fn rejected(degrees: &[usize], indices: &[usize], error: PhyError) {
    let mut storage = [(8, 8); 4];
    let result = SparseParity::from_degrees(2, degrees, indices, &mut storage);
    assert_eq!(result.err(), Some(error));
    assert_eq!(storage, [(8, 8); 4]);
}

#[test]
fn conflicting_descriptions_are_rejected_without_writing() {
    let degrees = PhyError::InvalidParameter("check degrees");
    rejected(&[2, 2], &[0, 1, 1], degrees);
    rejected(&[1, 1], &[0, 1, 1], degrees);
    rejected(&[usize::MAX, 4], &[0, 1, 1], degrees);
    let index = PhyError::InvalidParameter("variable index");
    rejected(&[2, 1], &[0, 2, 1], index);
}
