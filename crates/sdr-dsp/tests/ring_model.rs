use sdr_dsp::Iq32;
use std::collections::VecDeque;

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
