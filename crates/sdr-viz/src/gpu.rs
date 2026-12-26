use crate::{ConstellationHistory, Waterfall};
use sdr_dsp::PhyError;

/// An `R32Float` texture for a [`Waterfall`], `bins` wide and `capacity` high.
/// Texture rows are ring slots, so drawing starts at [`Waterfall::oldest_texture_row`].
///
/// Draw [`Waterfall::len`] rows, not `capacity`: after an upload only slots `0..len()`
/// hold the store's rows. Counting from the oldest, the row at age `a < len()` is in slot
/// `(oldest_texture_row() + a) % len()`. A texture reused after a shrink and a grow
/// keeps old rows in the other slots.
pub struct WaterfallTexture {
    texture: wgpu::Texture,
    staging: Vec<u8>,
}

impl WaterfallTexture {
    /// Matches the current size of `store`, so create a new one after a resize.
    /// Only pending rows reach a new texture. If `store` has uploaded before, call
    /// `store.resize(store.capacity())` to queue every kept row again.
    /// Rejects a size above the device limit before any GPU call.
    pub fn new(device: &wgpu::Device, store: &Waterfall) -> Result<Self, PhyError> {
        let limit = device.limits().max_texture_dimension_2d;
        let fit = |len: usize| {
            u32::try_from(len)
                .ok()
                .filter(|&len| len <= limit)
                .ok_or(PhyError::InvalidParameter("size"))
        };
        let mut staging = Vec::new();
        staging
            .try_reserve_exact(store.bins() * size_of::<f32>())
            .map_err(|_| PhyError::InvalidParameter("size"))?;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("waterfall"),
            size: wgpu::Extent3d {
                width: fit(store.bins())?,
                height: fit(store.capacity())?,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Ok(Self { texture, staging })
    }

    /// Writes the pending rows of `store` to their slots and returns the row count.
    /// A store of another size is refused and keeps its rows pending.
    /// A lost device or a foreign queue is reported by `wgpu`, not here, so recreate
    /// the texture, call `store.resize(store.capacity())` and upload to refill it.
    pub fn upload(
        &mut self,
        queue: &wgpu::Queue,
        store: &mut Waterfall,
    ) -> Result<usize, PhyError> {
        let (width, height) = (self.texture.width(), self.texture.height());
        if (store.bins(), store.capacity()) != (width as usize, height as usize) {
            return Err(PhyError::InvalidParameter("size"));
        }
        let mut rows = 0;
        for (slot, values) in store.take_uploads() {
            self.staging.clear();
            self.staging
                .extend(values.iter().flat_map(|value| value.to_ne_bytes()));
            let mut target = self.texture.as_image_copy();
            target.origin.y = slot as u32;
            let row = wgpu::Extent3d {
                width,
                height: 1,
                depth_or_array_layers: 1,
            };
            let layout = wgpu::TexelCopyBufferLayout::default();
            queue.write_texture(target, &self.staging, layout, row);
            rows += 1;
        }
        Ok(rows)
    }

    /// The texture to bind or copy from.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}

/// A vertex buffer for a [`ConstellationHistory`], two unscaled `f32` values (`re`, `im`)
/// per point, oldest first.
pub struct ConstellationBuffer {
    buffer: wgpu::Buffer,
    staging: Vec<u8>,
}

impl ConstellationBuffer {
    /// Holds as many points as the capacity of `history`.
    /// Rejects a size above the device limit before any GPU call.
    pub fn new(device: &wgpu::Device, history: &ConstellationHistory) -> Result<Self, PhyError> {
        let refused = PhyError::InvalidParameter("size");
        let size = history
            .capacity()
            .checked_mul(2 * size_of::<f32>())
            .filter(|&size| size as u64 <= device.limits().max_buffer_size)
            .ok_or(refused)?;
        let mut staging = Vec::new();
        staging.try_reserve_exact(size).map_err(|_| refused)?;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("constellation"),
            size: size as u64,
            usage: wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        Ok(Self { buffer, staging })
    }

    /// Writes the held points from the start of the buffer and returns how many to draw.
    /// Bytes past that count are stale. A history of another capacity is refused.
    pub fn upload(
        &mut self,
        queue: &wgpu::Queue,
        history: &ConstellationHistory,
    ) -> Result<u32, PhyError> {
        if history.capacity() as u64 * 8 != self.buffer.size() {
            return Err(PhyError::InvalidParameter("size"));
        }
        let points = history.points();
        let count = u32::try_from(points.len()).map_err(|_| PhyError::InvalidParameter("size"))?;
        if count > 0 {
            self.staging.clear();
            self.staging.extend(points.flat_map(|point| {
                [point.re, point.im]
                    .map(f32::to_ne_bytes)
                    .into_iter()
                    .flatten()
            }));
            queue.write_buffer(&self.buffer, 0, &self.staging);
        }
        Ok(count)
    }

    /// The buffer to bind or copy from.
    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }
}
