//! Helpers the render tests use to read frames back from the GPU and compare their pixels.

use glam::{IVec2, Vec2};

use crate::graphics::Gpu;
use crate::physics::{check_collision_point_rec, get_collision_rec};
use crate::types::{FRect, IRect};

/// Starts a GPU of its own for the calling test, without a window.
///
/// The GPU checks errors per device, so every test that draws starts a GPU of its own.
///
/// Returns `None` when no GPU could be started, and the test that needs it fails on its assert.
#[must_use]
pub fn create_gpu_of_the_test() -> Option<Gpu> {
    const NAME_OF_THE_GPU_OF_THE_TEST: &str = "fenrir test";
    Gpu::new_headless(NAME_OF_THE_GPU_OF_THE_TEST)
}

/// The pixels of a texture read back from the GPU, as rows of RGBA bytes without padding.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// The RGBA bytes of the pixels, row after row.
    pub pixels: Vec<u8>,
    /// The size of the texture.
    pub size: IVec2,
}

impl Snapshot {
    /// Creates a snapshot of pixels of a size.
    #[must_use]
    pub(crate) const fn new(pixels: Vec<u8>, size: IVec2) -> Self {
        Self { pixels, size }
    }
}

/// Returns whether two images of the same size hold no pixel that differs by at least the
/// difference.
#[must_use]
pub fn are_images_same_within_difference(
    pixels: &[u8],
    size: IVec2,
    pixels_other: &[u8],
    size_other: IVec2,
    difference_at_least: i32,
) -> bool {
    if pixels.is_empty() || pixels_other.is_empty() || size != size_other {
        return false;
    }

    for y in 0..size.y {
        for x in 0..size.x {
            let pixel_image_color = read_pixel_image_by_place(pixels, size, IVec2::new(x, y));
            let pixel_image_color_other =
                read_pixel_image_by_place(pixels_other, size_other, IVec2::new(x, y));
            if is_color_different_from_background_by_difference(
                pixel_image_color,
                pixel_image_color_other,
                difference_at_least,
            ) {
                return false;
            }
        }
    }

    true
}

/// Returns the rectangle in an image that a rectangle of a projection covers, cut at the edges of
/// the image.
#[must_use]
pub fn calculate_rect_in_image_by_rect_projection(
    rect_projection: FRect,
    image_size: IVec2,
    projection_size: IVec2,
) -> IRect {
    if projection_size.x <= 0 || projection_size.y <= 0 {
        return IRect::new(0, 0, 0, 0);
    }

    let scale = image_size.as_vec2() / projection_size.as_vec2();
    let corner_projection = Vec2::new(rect_projection.x, rect_projection.y);
    let size_projection = Vec2::new(rect_projection.w, rect_projection.h);
    let first = (corner_projection * scale).as_ivec2();
    let last = ((corner_projection + size_projection) * scale).as_ivec2();
    let first = first.clamp(IVec2::ZERO, image_size);
    let last = last.clamp(first, image_size);

    IRect::new(first.x, first.y, last.x - first.x, last.y - first.y)
}

/// Copies a texture back from the GPU into a snapshot.
///
/// Returns `None` when the size is not positive, the format has no texel size, or the copy
/// fails.
#[must_use]
pub fn download_texture_into_a_snapshot(
    format: wgpu::TextureFormat,
    gpu: &Gpu,
    texture: &wgpu::Texture,
    size_texture: IVec2,
) -> Option<Snapshot> {
    let (Ok(width), Ok(height)) = (u32::try_from(size_texture.x), u32::try_from(size_texture.y))
    else {
        tracing::warn!(
            "utils | the texture of {} by {} to read back or its device is missing",
            size_texture.x,
            size_texture.y
        );
        return None;
    };
    if width == 0 || height == 0 {
        tracing::warn!(
            "utils | the texture of {} by {} to read back or its device is missing",
            size_texture.x,
            size_texture.y
        );
        return None;
    }

    let texel_size = format.block_copy_size(None)?;
    let row_size = width * texel_size;
    let padded_row_size = row_size.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("utils snapshot"),
        size: u64::from(padded_row_size) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("utils snapshot"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row_size),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let _submission = gpu.queue.submit([encoder.finish()]);

    let (sender, receiver) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _sent = sender.send(result);
    });
    gpu.wait_until_idle();
    match receiver.recv() {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            tracing::warn!("utils | the snapshot could not be read back: {error}");
            return None;
        }
        Err(error) => {
            tracing::warn!("utils | the snapshot could not be read back: {error}");
            return None;
        }
    }

    let pixels = copy_rows_of_mapped_buffer(
        &buffer,
        usize::try_from(row_size).ok()?,
        usize::try_from(padded_row_size).ok()?,
        usize::try_from(height).ok()?,
    );
    buffer.unmap();

    Some(Snapshot::new(pixels?, size_texture))
}

/// Copies the rows of a mapped buffer without their padding, so the mapped view of the buffer
/// ends when this returns and the buffer can be unmapped.
///
/// Returns `None` when the buffer could not be mapped or holds a row shorter than the row size.
#[must_use]
fn copy_rows_of_mapped_buffer(
    buffer: &wgpu::Buffer,
    row_size: usize,
    padded_row_size: usize,
    height: usize,
) -> Option<Vec<u8>> {
    let mapped = match buffer.get_mapped_range(..) {
        Ok(mapped) => mapped,
        Err(error) => {
            tracing::warn!("utils | the snapshot could not be mapped: {error}");
            return None;
        }
    };
    let mut result = Vec::with_capacity(row_size * height);
    for row in mapped.chunks(padded_row_size) {
        result.extend_from_slice(row.get(..row_size)?);
    }

    Some(result)
}

/// Returns whether any pixel of a rectangle of an image differs from the background by at least
/// the difference. A rectangle that does not lie inside the image never differs.
#[must_use]
pub fn is_any_pixel_rect_different_from_background_by_difference(
    pixels: &[u8],
    image_size: IVec2,
    rect_image: IRect,
    background: [u8; 4],
    difference_at_least: i32,
) -> bool {
    let rect_of_the_image = IRect::new(0, 0, image_size.x, image_size.y);
    let rect_image_is_inside_image = get_collision_rec(rect_image, rect_of_the_image) == rect_image;
    if pixels.is_empty() || !rect_image_is_inside_image {
        return false;
    }

    for y in rect_image.y..rect_image.y + rect_image.h {
        for x in rect_image.x..rect_image.x + rect_image.w {
            let pixel_image = read_pixel_image_by_place(pixels, image_size, IVec2::new(x, y));
            if is_color_different_from_background_by_difference(
                pixel_image,
                background,
                difference_at_least,
            ) {
                return true;
            }
        }
    }

    false
}

/// Returns whether a red, green or blue channel of a color differs from the background by at
/// least the difference.
#[must_use]
pub fn is_color_different_from_background_by_difference(
    color: [u8; 4],
    background: [u8; 4],
    difference_at_least: i32,
) -> bool {
    let [red, green, blue, _] = color;
    let [red_background, green_background, blue_background, _] = background;
    let difference = [
        (i32::from(red) - i32::from(red_background)).abs(),
        (i32::from(green) - i32::from(green_background)).abs(),
        (i32::from(blue) - i32::from(blue_background)).abs(),
    ];

    difference.into_iter().max().unwrap_or(0) >= difference_at_least
}

/// Returns the color of the pixel at a place of an image, or zero bytes for a place outside it.
#[must_use]
pub fn read_pixel_image_by_place(pixels: &[u8], image_size: IVec2, place: IVec2) -> [u8; 4] {
    let rect_of_the_image = IRect::new(0, 0, image_size.x, image_size.y);
    let place_is_inside_image = check_collision_point_rec(place, rect_of_the_image);
    if pixels.is_empty() || !place_is_inside_image {
        return [0, 0, 0, 0];
    }

    let (Ok(x), Ok(y), Ok(width)) = (
        usize::try_from(place.x),
        usize::try_from(place.y),
        usize::try_from(image_size.x),
    ) else {
        return [0, 0, 0, 0];
    };

    const COLOR_BYTE_COUNT: usize = 4;
    let offset = (y * width + x) * COLOR_BYTE_COUNT;
    pixels
        .get(offset..offset + COLOR_BYTE_COUNT)
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .unwrap_or([0, 0, 0, 0])
}

#[cfg(test)]
#[path = "test_helpers_tests.rs"]
mod tests;
