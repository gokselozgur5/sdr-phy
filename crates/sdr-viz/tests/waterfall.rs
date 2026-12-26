use sdr_viz::Waterfall;

fn read(store: &Waterfall) -> Vec<Vec<f32>> {
    store.rows().map(<[f32]>::to_vec).collect()
}

#[test]
fn wrapped_cursor_reads_oldest_first() {
    let mut store = Waterfall::new(3, 2);
    for value in 0..5 {
        store.push(&[value as f32; 2]);
    }
    assert_eq!(read(&store), [[2.0; 2], [3.0; 2], [4.0; 2]]);
}
