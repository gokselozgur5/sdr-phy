#![cfg(feature = "gpu-tests")]

use sdr_dsp::{Iq32, PhyError};
use sdr_viz::{wgpu, ConstellationBuffer, ConstellationHistory};
use std::future::Future;
use std::task::{Context, Poll, Waker};

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        std::thread::yield_now();
    }
}

fn open(descriptor: wgpu::InstanceDescriptor) -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(descriptor);
    let options = wgpu::RequestAdapterOptions::default();
    let adapter = block_on(instance.request_adapter(&options)).expect("no adapter");
    println!("adapter: {}", adapter.get_info().name);
    block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("no device")
}

/// A device that validates every call and executes none of them.
fn noop_device() -> (wgpu::Device, wgpu::Queue) {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::NOOP;
    descriptor.backend_options.noop = wgpu::NoopBackendOptions::enabled();
    open(descriptor)
}

fn scoped<T>(device: &wgpu::Device, run: impl FnOnce() -> T) -> (T, Option<wgpu::Error>) {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let output = run();
    (output, block_on(scope.pop()))
}

/// Holds `count` points in a history of `capacity`.
fn filled(capacity: usize, count: usize) -> ConstellationHistory {
    let mut history = ConstellationHistory::new(capacity).unwrap();
    history.push(&vec![Iq32 { re: 1.0, im: 1.0 }; count]);
    history
}

#[test]
fn an_empty_history_draws_nothing_and_another_capacity_is_refused() {
    let (device, queue) = noop_device();
    let ((), error) = scoped(&device, || {
        let mut history = filled(2, 3);
        assert_eq!(history.capacity(), 2);
        let mut binding = ConstellationBuffer::new(&device, &history).unwrap();
        assert_eq!(binding.upload(&queue, &history), Ok(2));
        history.reset();
        assert_eq!(binding.upload(&queue, &history), Ok(0));
        let size = Err(PhyError::InvalidParameter("size"));
        for (capacity, count) in [(1, 1), (3, 1), (3, 0)] {
            assert_eq!(binding.upload(&queue, &filled(capacity, count)), size);
        }
    });
    assert!(error.is_none(), "{error:?}");
}

#[test]
fn a_size_above_the_device_limit_is_refused_before_the_device_sees_it() {
    let (device, _queue) = noop_device();
    let limit = (device.limits().max_buffer_size / 8) as usize;
    let history = filled(limit + 1, 0);
    let (result, error) = scoped(&device, || ConstellationBuffer::new(&device, &history));
    assert_eq!(result.err(), Some(PhyError::InvalidParameter("size")));
    assert!(error.is_none(), "{error:?}");
    let history = filled(limit, 0);
    let (result, error) = scoped(&device, || ConstellationBuffer::new(&device, &history));
    let binding = result.unwrap();
    assert_eq!(binding.buffer().size(), limit as u64 * 8);
    let usage =
        wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC;
    assert_eq!(binding.buffer().usage(), usage);
    assert!(error.is_none(), "{error:?}");
}

/// Copies the whole buffer out as `f32` values.
fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, source: &wgpu::Buffer) -> Vec<f32> {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: source.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(source, 0, &buffer, 0, source.size());
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = slice.get_mapped_range().unwrap();
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&value| f32::from_ne_bytes(value))
        .collect()
}

#[test]
#[ignore = "needs a GPU adapter"]
fn points_reach_gpu_memory_oldest_first_and_unscaled() {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::PRIMARY;
    let (device, queue) = open(descriptor);
    let mut history = ConstellationHistory::new(2).unwrap();
    history.push(&[
        Iq32 { re: 1.0, im: 1.0 },
        Iq32 { re: -1.0, im: 1.0 },
        Iq32 { re: 1.0, im: -1.0 },
    ]);
    let mut binding = ConstellationBuffer::new(&device, &history).unwrap();
    assert_eq!(binding.upload(&queue, &history), Ok(2));
    let values = read_back(&device, &queue, binding.buffer());
    assert_eq!(values, [-1.0, 1.0, 1.0, -1.0]);
    history.reset();
    assert_eq!(binding.upload(&queue, &history), Ok(0));
}
