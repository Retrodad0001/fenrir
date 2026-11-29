//! Uploads pictures to the GPU and loads the images of the pack of the demo.

use fenrir_utils::asset_management::{Pack, load_surface_from_pack};
use fenrir_utils::graphics::{
    Gpu, GpuUpload, GpuUploadRegion, create_properties_with_debug_name,
    try_upload_bytes_to_gpu_once,
};

/// Creates a texture that shaders sample and uploads the rows of pixels into it.
///
/// Returns `None` when the texture could not be created or the pixels could not be uploaded.
#[must_use]
pub(crate) fn create_texture_and_upload_pixels(
    device: &Gpu,
    pixels: &[u8],
    width: u32,
    height: u32,
    pitch: u32,
    format: wgpu::TextureFormat,
    name: &str,
) -> Option<wgpu::Texture> {
    let Some(gpu_texture_format_texel_block_size) = format.block_copy_size(None) else {
        tracing::warn!("many_lights_demo | the texture {name} has a format without a texel size");
        return None;
    };
    let label = create_properties_with_debug_name(name);

    let error_scope = device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let result = device.device.create_texture(&wgpu::TextureDescriptor {
        label: label.as_deref(),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::warn!("many_lights_demo | the texture {name} could not be created: {error}");
        return None;
    }

    let row_size = usize::try_from(width * gpu_texture_format_texel_block_size).ok()?;
    let pitch = usize::try_from(pitch).ok()?;
    let height_in_rows = usize::try_from(height).ok()?;
    let mut pixel_bytes = Vec::with_capacity(row_size * height_in_rows);
    for row in 0..height_in_rows {
        let first = row * pitch;
        let Some(source_row) = pixels.get(first..first + row_size) else {
            tracing::warn!(
                "many_lights_demo | the pixels of the texture {name} end before its row {row}"
            );
            return None;
        };

        pixel_bytes.extend_from_slice(source_row);
    }

    let uploads = [GpuUpload::new(
        0,
        GpuUploadRegion::Texture {
            texture: &result,
            layer: 0,
            x: 0,
            y: 0,
            w: width,
            h: height,
        },
    )];
    if !try_upload_bytes_to_gpu_once(device, &pixel_bytes, &uploads, name) {
        return None;
    }

    Some(result)
}

/// Loads an image of the pack and converts it to RGBA bytes.
///
/// Returns `None` when the pack does not hold the image or it is no image.
#[must_use]
pub(crate) fn load_surface_of_image_from_pack(
    file: &str,
    asset_pack: &Pack,
) -> Option<image::RgbaImage> {
    let surface_loaded = load_surface_from_pack(file, asset_pack)?;

    Some(surface_loaded.to_rgba8())
}
