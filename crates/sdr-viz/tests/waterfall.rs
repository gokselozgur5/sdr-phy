use sdr_viz::Waterfall;

fn read(store: &Waterfall) -> Vec<Vec<f32>> {
    store.rows().map(<[f32]>::to_vec).collect()
}

#[test]
fn wrapped_cursor_reads_oldest_first() {
    let mut store = Waterfall::new(3, 2).unwrap();
    for value in 0..5 {
        store.push(&[value as f32; 2]).unwrap();
    }
    assert_eq!(read(&store), [[2.0; 2], [3.0; 2], [4.0; 2]]);
}

#[test]
fn bad_geometry_is_refused_without_disturbing_rows() {
    assert!(Waterfall::new(0, 2).is_err());
    assert!(Waterfall::new(2, 0).is_err());
    assert!(Waterfall::new(usize::MAX, 2).is_err());
    let mut store = Waterfall::new(2, 2).unwrap();
    store.push(&[1.0; 2]).unwrap();
    assert!(store.push(&[9.0]).is_err());
    assert!(store.push(&[9.0; 3]).is_err());
    assert_eq!(read(&store), [[1.0; 2]]);
}

#[test]
fn resizing_a_wrapped_cursor_keeps_chronological_order() {
    let mut store = Waterfall::new(3, 1).unwrap();
    for value in 0..5 {
        store.push(&[value as f32]).unwrap();
    }
    store.resize(2).unwrap();
    assert_eq!(read(&store), [[3.0], [4.0]]);
    store.resize(4).unwrap();
    for value in 5..7 {
        store.push(&[value as f32]).unwrap();
    }
    assert_eq!(read(&store), [[3.0], [4.0], [5.0], [6.0]]);
    store.push(&[7.0]).unwrap();
    assert_eq!(read(&store), [[4.0], [5.0], [6.0], [7.0]]);
    assert!(store.resize(0).is_err());
    assert_eq!(read(&store).len(), 4);
}
