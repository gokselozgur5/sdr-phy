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
