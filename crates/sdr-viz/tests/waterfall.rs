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
    assert!(Waterfall::new(usize::MAX, 1).is_err());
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

fn upload(store: &mut Waterfall, texture: &mut [f32]) -> usize {
    store
        .take_uploads()
        .map(|(row, values)| texture[row] = values[0])
        .count()
}

#[test]
fn backpressure_drops_only_obsolete_rows() {
    let mut store = Waterfall::new(3, 1).unwrap();
    let mut texture = [-1.0; 3];
    store.push(&[0.0]).unwrap();
    assert_eq!(upload(&mut store, &mut texture), 1);
    for value in 1..8 {
        store.push(&[value as f32]).unwrap();
    }
    assert_eq!(upload(&mut store, &mut texture), 3);
    assert_eq!(store.dropped(), 4);
    texture.rotate_left(store.oldest_texture_row());
    assert_eq!(texture, [5.0, 6.0, 7.0]);
    assert_eq!(upload(&mut store, &mut texture), 0);
}

#[test]
fn resize_uploads_kept_rows_and_counts_lost_ones() {
    let mut store = Waterfall::new(3, 1).unwrap();
    for value in 0..3 {
        store.push(&[value as f32]).unwrap();
    }
    store.resize(2).unwrap();
    assert_eq!(store.dropped(), 1);
    let mut texture = [-1.0; 2];
    assert_eq!(upload(&mut store, &mut texture), 2);
    assert_eq!(texture, [1.0, 2.0]);
    store.resize(4).unwrap();
    assert_eq!(upload(&mut store, &mut [-1.0; 4]), 2);
    assert_eq!(store.dropped(), 1);
}

#[test]
fn overwriting_an_uploaded_row_after_resize_is_not_a_drop() {
    let mut store = Waterfall::new(2, 1).unwrap();
    store.push(&[0.0]).unwrap();
    store.push(&[1.0]).unwrap();
    assert_eq!(upload(&mut store, &mut [-1.0; 2]), 2);
    store.resize(2).unwrap();
    store.push(&[2.0]).unwrap();
    assert_eq!(store.dropped(), 0);
}

#[test]
fn shrinking_twice_never_drops_uploaded_rows() {
    let mut store = Waterfall::new(3, 1).unwrap();
    for value in 0..3 {
        store.push(&[value as f32]).unwrap();
    }
    assert_eq!(upload(&mut store, &mut [-1.0; 3]), 3);
    store.resize(3).unwrap();
    store.resize(1).unwrap();
    assert_eq!(store.dropped(), 0);
}

#[test]
fn geometry_is_readable_and_follows_resize() {
    let mut store = Waterfall::new(3, 2).unwrap();
    assert_eq!((store.bins(), store.capacity()), (2, 3));
    store.resize(5).unwrap();
    assert_eq!((store.bins(), store.capacity()), (2, 5));
}

#[test]
fn len_counts_only_rows_that_hold_data() {
    let mut store = Waterfall::new(4, 1).unwrap();
    assert_eq!(store.len(), 0);
    assert!(store.is_empty());
    store.push(&[0.0]).unwrap();
    assert_eq!(store.len(), 1);
    assert!(!store.is_empty());
    for value in 1..4 {
        store.push(&[value as f32]).unwrap();
    }
    store.resize(2).unwrap();
    store.resize(4).unwrap();
    assert_eq!(store.len(), 2);
    let slots: Vec<usize> = store.take_uploads().map(|(slot, _)| slot).collect();
    assert_eq!(slots, [0, 1]);
}
