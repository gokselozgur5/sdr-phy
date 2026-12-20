use sdr_dsp::{Iq32, IqRing};
use std::collections::VecDeque;

const SENTINEL: Iq32 = Iq32 {
    re: 91.0,
    im: -73.0,
};

fn sample(index: u32) -> Iq32 {
    Iq32 {
        re: index as f32,
        im: -(index as f32),
    }
}

/// Independent bounded FIFO used as the expected result.
struct Model {
    queue: VecDeque<Iq32>,
    capacity: usize,
}

impl Model {
    fn new(capacity: usize) -> Self {
        Self {
            queue: VecDeque::new(),
            capacity,
        }
    }

    fn push(&mut self, samples: &[Iq32]) -> usize {
        let accepted = samples.len().min(self.capacity - self.queue.len());
        self.queue.extend(samples[..accepted].iter().copied());
        accepted
    }

    fn pop(&mut self, output: &mut [Iq32]) -> usize {
        let taken = output.len().min(self.queue.len());
        for (slot, queued) in output.iter_mut().zip(self.queue.drain(..taken)) {
            *slot = queued;
        }
        taken
    }
}

#[test]
fn reference_model_keeps_fifo_and_capacity() {
    let mut model = Model::new(2);
    assert_eq!(model.push(&[sample(1), sample(2), sample(3)]), 2);
    let mut out = [Iq32::default(); 2];
    assert_eq!(model.pop(&mut out), 2);
    assert_eq!(out, [sample(1), sample(2)]);
}

fn compare_push(
    ring: &IqRing,
    model: &mut Model,
    produced: &mut u32,
    count: usize,
) -> Result<(), String> {
    let incoming: Vec<_> = (0..count)
        .map(|offset| sample(*produced + offset as u32))
        .collect();
    let ring_accepted = ring.push(&incoming);
    let model_accepted = model.push(&incoming);
    if ring_accepted != model_accepted {
        return Err(format!(
            "accepted {ring_accepted} != {model_accepted} for push {count}"
        ));
    }
    *produced += ring_accepted as u32;
    Ok(())
}

fn compare_pop(ring: &IqRing, model: &mut Model, count: usize) -> Result<(), String> {
    let mut ring_out = vec![SENTINEL; count];
    let mut model_out = vec![SENTINEL; count];
    let ring_taken = ring.pop(&mut ring_out);
    let model_taken = model.pop(&mut model_out);
    if ring_taken != model_taken {
        return Err(format!(
            "taken {ring_taken} != {model_taken} for pop {count}"
        ));
    }
    if ring_out != model_out {
        return Err(format!("FIFO mismatch for pop {count}"));
    }
    Ok(())
}

#[test]
fn ring_matches_model_on_one_short_schedule() {
    let ring = IqRing::new(2).expect("capacity");
    let mut model = Model::new(2);
    let mut produced = 0;
    compare_push(&ring, &mut model, &mut produced, 3).expect("push");
    compare_pop(&ring, &mut model, 1).expect("pop");
    compare_push(&ring, &mut model, &mut produced, 2).expect("push");
    compare_pop(&ring, &mut model, 3).expect("pop");
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Push(usize),
    Pop(usize),
}

fn schedules(max_len: usize, max_request: usize) -> Vec<Vec<usize>> {
    let mut all = vec![Vec::new()];
    let mut layer = vec![Vec::new()];
    for _ in 0..max_len {
        let mut next = Vec::new();
        for prefix in &layer {
            for request in 0..=max_request {
                let mut item = prefix.clone();
                item.push(request);
                next.push(item);
            }
        }
        all.extend(next.iter().cloned());
        layer = next;
    }
    all
}

fn interleavings(producer: &[usize], consumer: &[usize]) -> Vec<Vec<Op>> {
    match (producer.split_first(), consumer.split_first()) {
        (None, None) => vec![Vec::new()],
        (Some((&push, rest)), None) => with_head(Op::Push(push), interleavings(rest, consumer)),
        (None, Some((&pop, rest))) => with_head(Op::Pop(pop), interleavings(producer, rest)),
        (Some((&push, prest)), Some((&pop, crest))) => {
            let mut out = with_head(Op::Push(push), interleavings(prest, consumer));
            out.extend(with_head(Op::Pop(pop), interleavings(producer, crest)));
            out
        }
    }
}

fn with_head(op: Op, mut tails: Vec<Vec<Op>>) -> Vec<Vec<Op>> {
    tails.iter_mut().for_each(|tail| tail.insert(0, op));
    tails
}

#[test]
fn short_schedules_cover_push_pop_interleavings() {
    assert_eq!(schedules(1, 1).len(), 3);
    assert!(matches!(interleavings(&[1], &[2])[1][0], Op::Pop(2)));
    assert!(matches!(interleavings(&[1], &[2])[0][0], Op::Push(1)));
}

fn try_replay(capacity: usize, ops: &[Op]) -> Result<(), String> {
    let ring = IqRing::new(capacity).expect("capacity");
    let mut model = Model::new(capacity);
    let mut produced = 0;
    for (step, &op) in ops.iter().enumerate() {
        let result = match op {
            Op::Push(count) => compare_push(&ring, &mut model, &mut produced, count),
            Op::Pop(count) => compare_pop(&ring, &mut model, count),
        };
        result.map_err(|error| format!("step {step} {op:?}: {error}"))?;
    }
    compare_pop(&ring, &mut model, capacity).map_err(|error| format!("drain: {error}"))
}

fn replay(capacity: usize, ops: &[Op]) {
    if try_replay(capacity, ops).is_ok() {
        return;
    }
    for len in 0..=ops.len() {
        let prefix = &ops[..len];
        if let Err(detail) = try_replay(capacity, prefix) {
            panic!("capacity {capacity}, smallest mismatch {prefix:?}: {detail}");
        }
    }
}

#[test]
fn short_schedules_match_the_model_at_capacities_one_through_four() {
    for capacity in 1..=4 {
        let producer = schedules(3, capacity + 1);
        let consumer = schedules(3, capacity + 1);
        for push_plan in &producer {
            for pop_plan in &consumer {
                for ops in interleavings(push_plan, pop_plan) {
                    replay(capacity, &ops);
                }
            }
        }
    }
}

#[test]
fn fifo_and_accepted_counts_hold_through_counter_wraparound() {
    let push_pace = [3usize, 1, 4, 0, 2, 5];
    let pop_pace = [1usize, 4, 0, 2, 5, 3];
    for capacity in 1..=4 {
        let mut ops = Vec::new();
        let mut model = Model::new(capacity);
        let mut produced = 0u32;
        for step in 0..80 {
            let push = push_pace[step % push_pace.len()];
            let incoming: Vec<_> = (0..push)
                .map(|offset| sample(produced + offset as u32))
                .collect();
            produced += model.push(&incoming) as u32;
            let pop = pop_pace[step % pop_pace.len()];
            let mut outgoing = vec![Iq32::default(); pop];
            model.pop(&mut outgoing);
            ops.push(Op::Push(push));
            ops.push(Op::Pop(pop));
        }
        replay(capacity, &ops);
        assert!(
            produced as usize > capacity * 8,
            "capacity {capacity} produced {produced}, expected repeated wraparound"
        );
    }

    let capacity = 3;
    let ring = IqRing::new(capacity).expect("capacity");
    let mut model = Model::new(capacity);
    let mut produced = 0u32;
    compare_push(&ring, &mut model, &mut produced, 2).expect("prefix");
    let write = usize::MAX - 1;
    ring.seed_counters(write, write - 2);
    let before = produced;
    compare_push(&ring, &mut model, &mut produced, 2).expect("fill");
    compare_pop(&ring, &mut model, 1).expect("free");
    compare_push(&ring, &mut model, &mut produced, 1).expect("wrap store");
    compare_pop(&ring, &mut model, 1).expect("after wrap");
    compare_push(&ring, &mut model, &mut produced, 1).expect("post-wrap store");
    compare_pop(&ring, &mut model, capacity).expect("drain");
    assert!(
        produced - before >= 2,
        "capacity 3 accepted {}, expected pushes across usize wrap",
        produced - before
    );
    assert_eq!(write.wrapping_add((produced - before) as usize), 1);
}
