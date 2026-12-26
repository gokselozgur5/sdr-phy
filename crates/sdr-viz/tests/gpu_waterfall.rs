#![cfg(feature = "gpu-tests")]

use sdr_dsp::PhyError;
use sdr_viz::{wgpu, Waterfall, WaterfallTexture};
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

/// Proves that the scopes below would see an invalid write.
#[test]
fn a_write_past_the_last_row_is_a_validation_error() {
    let (device, queue) = noop_device();
    let store = Waterfall::new(3, 4).unwrap();
    let binding = WaterfallTexture::new(&device, &store).unwrap();
    let mut target = binding.texture().as_image_copy();
    target.origin.y = binding.texture().height();
    let row = wgpu::Extent3d {
        width: 4,
        height: 1,
        depth_or_array_layers: 1,
    };
    let layout = wgpu::TexelCopyBufferLayout::default();
    let (_, error) = scoped(&device, || {
        queue.write_texture(target, &[0; 16], layout, row)
    });
    assert!(matches!(error, Some(wgpu::Error::Validation { .. })));
}

/// Rows `0..5`, where bin `b` of row `k` holds `k * 100 + b`.
fn filled(capacity: usize, bins: usize) -> Waterfall {
    let mut store = Waterfall::new(capacity, bins).unwrap();
    for k in 0..5 {
        let row: Vec<f32> = (0..bins).map(|bin| (k * 100 + bin) as f32).collect();
        store.push(&row).unwrap();
    }
    store
}

#[test]
fn a_store_of_another_size_is_refused_and_keeps_its_rows_pending() {
    let (device, queue) = noop_device();
    let size = Err(PhyError::InvalidParameter("size"));
    let ((), error) = scoped(&device, || {
        let mut store = filled(3, 4);
        let mut old = WaterfallTexture::new(&device, &store).unwrap();
        assert_eq!(old.upload(&queue, &mut store), Ok(3));
        store.resize(2).unwrap();
        assert_eq!(old.upload(&queue, &mut store), size);
        let mut new = WaterfallTexture::new(&device, &store).unwrap();
        assert_eq!(new.upload(&queue, &mut store), Ok(2));
        let mut wider = filled(2, 5);
        assert_eq!(new.upload(&queue, &mut wider), size);
        assert_eq!(wider.take_uploads().count(), 2);
    });
    assert!(error.is_none(), "{error:?}");
}
