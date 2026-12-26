use crate::Waterfall;
use sdr_dsp::PhyError;

/// An `R32Float` texture for a [`Waterfall`], `bins` wide and `capacity` high.
/// Texture rows are ring slots, so drawing starts at [`Waterfall::oldest_texture_row`].
pub struct WaterfallTexture {
    texture: wgpu::Texture,
}

impl WaterfallTexture {
    /// Matches the current size of `store`, so create a new one after a resize.
    /// Rejects a size above the device limit before any GPU call.
    pub fn new(device: &wgpu::Device, store: &Waterfall) -> Result<Self, PhyError> {
        let limit = device.limits().max_texture_dimension_2d;
        let fit = |len: usize| {
            u32::try_from(len)
                .ok()
                .filter(|&len| len <= limit)
                .ok_or(PhyError::InvalidParameter("size"))
        };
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
        Ok(Self { texture })
    }

    /// The texture to bind or copy from.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}
