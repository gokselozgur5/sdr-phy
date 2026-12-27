//! Rebuilds a CPU model of the waterfall texture after it is lost, filled only from uploads.

use sdr_viz::Waterfall;

/// Texture rows, `None` until an upload writes them.
type Texture = Vec<Option<f32>>;

fn blank(store: &Waterfall) -> Texture {
    vec![None; store.capacity()]
}

fn upload(texture: &mut Texture, store: &mut Waterfall) {
    for (row, values) in store.take_uploads() {
        texture[row] = Some(values[0]);
    }
}

fn push(texture: &mut Texture, store: &mut Waterfall, value: f32) {
    store.push(&[value]).unwrap();
    upload(texture, store);
}

/// Reads the valid rows from oldest to newest, as drawing does.
fn chronological(texture: &Texture, store: &Waterfall) -> Vec<f32> {
    (0..store.len())
        .map(|age| (store.oldest_texture_row() + age) % store.len())
        .map(|row| texture[row].expect("row never uploaded"))
        .collect()
}

/// A store of three one-bin rows after pushing 1 to 4, with its live texture.
fn recorded() -> (Texture, Waterfall) {
    let mut store = Waterfall::new(3, 1).unwrap();
    let mut texture = blank(&store);
    for value in [1.0, 2.0, 3.0, 4.0] {
        push(&mut texture, &mut store, value);
    }
    (texture, store)
}

/// Queues every retained row again and writes it to a fresh texture.
fn rebuild(store: &mut Waterfall, capacity: usize) -> Texture {
    store.resize(capacity).unwrap();
    let mut texture = blank(store);
    upload(&mut texture, store);
    texture
}

#[test]
fn rebuild_after_loss_matches_uninterrupted_replay() {
    let (replay, replayed) = recorded();
    let (lost, mut store) = recorded();
    drop(lost);
    let texture = rebuild(&mut store, 3);
    assert_eq!(chronological(&texture, &store), [2.0, 3.0, 4.0]);
    assert_eq!(
        chronological(&texture, &store),
        chronological(&replay, &replayed)
    );
}

#[test]
fn rebuild_after_shrink_keeps_newest_rows_only() {
    let (lost, mut store) = recorded();
    drop(lost);
    let mut texture = rebuild(&mut store, 2);
    assert_eq!(texture.len(), 2);
    assert_eq!(store.len(), 2);
    assert_eq!(chronological(&texture, &store), [3.0, 4.0]);
    push(&mut texture, &mut store, 5.0);
    assert_eq!(chronological(&texture, &store), [4.0, 5.0]);
}
