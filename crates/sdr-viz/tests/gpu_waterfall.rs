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

#[test]
fn a_size_above_the_device_limit_is_refused_before_the_device_sees_it() {
    let (device, _queue) = noop_device();
    let limit = device.limits().max_texture_dimension_2d as usize;
    for (capacity, bins) in [(1, limit + 1), (limit + 1, 1)] {
        let store = Waterfall::new(capacity, bins).unwrap();
        let (result, error) = scoped(&device, || WaterfallTexture::new(&device, &store));
        assert_eq!(result.err(), Some(PhyError::InvalidParameter("size")));
        assert!(error.is_none(), "{error:?}");
    }
    let store = Waterfall::new(1, limit).unwrap();
    let (result, error) = scoped(&device, || WaterfallTexture::new(&device, &store));
    let binding = result.unwrap();
    let texture = binding.texture();
    assert_eq!((texture.width() as usize, texture.height()), (limit, 1));
    assert_eq!(texture.format(), wgpu::TextureFormat::R32Float);
    let usage = wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::COPY_DST
        | wgpu::TextureUsages::COPY_SRC;
    assert_eq!(texture.usage(), usage);
    assert!(error.is_none(), "{error:?}");
}

/// Copies the whole texture out. A width of 64 makes rows of 256 bytes, the copy alignment.
fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<f32> {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(texture.width() * texture.height() * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let target = wgpu::TexelCopyBufferInfo {
        buffer: &buffer,
        layout: wgpu::TexelCopyBufferLayout {
            bytes_per_row: Some(texture.width() * 4),
            ..Default::default()
        },
    };
    encoder.copy_texture_to_buffer(texture.as_image_copy(), target, texture.size());
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = slice.get_mapped_range().unwrap();
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&texel| f32::from_ne_bytes(texel))
        .collect()
}

#[test]
#[ignore = "needs a GPU adapter"]
fn rows_reach_their_ring_slots_in_gpu_memory() {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::PRIMARY;
    let (device, queue) = open(descriptor);
    let rows = |starts: &[u16]| -> Vec<f32> {
        let row = |&start: &u16| (start..start + 64).map(f32::from);
        starts.iter().flat_map(row).collect()
    };
    let check = |store: &mut Waterfall, starts: &[u16], oldest| {
        let mut binding = WaterfallTexture::new(&device, store).unwrap();
        assert_eq!(binding.upload(&queue, store), Ok(starts.len()));
        assert_eq!(store.oldest_texture_row(), oldest);
        assert_eq!(read_back(&device, &queue, binding.texture()), rows(starts));
    };
    let mut store = filled(3, 64);
    check(&mut store, &[300, 400, 200], 2);
    store.resize(2).unwrap();
    check(&mut store, &[300, 400], 0);
}

/// Slots from `len` up may keep rows of an earlier upload, so they are not compared.
#[test]
#[ignore = "needs a GPU adapter"]
fn only_the_first_len_slots_match_the_store_in_gpu_memory() {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::PRIMARY;
    let (device, queue) = open(descriptor);
    let check = |binding: &mut WaterfallTexture, store: &mut Waterfall, len: usize| {
        assert_eq!(binding.upload(&queue, store), Ok(len));
        assert_eq!(store.len(), len);
        let texels = read_back(&device, &queue, binding.texture());
        let kept: Vec<f32> = store.rows().flatten().copied().collect();
        assert_eq!(texels[..len * 64], kept);
    };
    let mut store = Waterfall::new(4, 64).unwrap();
    let mut binding = WaterfallTexture::new(&device, &store).unwrap();
    store.push(&[7.0; 64]).unwrap();
    check(&mut binding, &mut store, 1);
    let mut store = Waterfall::new(4, 64).unwrap();
    let mut binding = WaterfallTexture::new(&device, &store).unwrap();
    for value in [1.0, 2.0, 3.0, 4.0] {
        store.push(&[value; 64]).unwrap();
    }
    check(&mut binding, &mut store, 4);
    store.resize(2).unwrap();
    store.resize(4).unwrap();
    check(&mut binding, &mut store, 2);
}
