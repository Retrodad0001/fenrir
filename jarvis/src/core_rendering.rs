//! Draws the picture of jarvis and the interface, and loads and saves pictures.

use std::io::Cursor;

use fenrir_utils::file_helpers::try_save_bytes_to_file;
use fenrir_utils::graphics::{
    Gpu, QUAD_INDEX_COUNT, SpriteInstance, bind_quad_and_instances,
    create_sprite_instance_from_page, upload_to_instance_buffer,
};
use fenrir_utils::types::{FColor, FRect};
use glam::{IVec2, Mat4, Vec2};
use image::ImageEncoder;

use crate::core_graphics::{Renderer, WavePipeline};
use crate::file_handling::load_bytes_of_file;
use crate::shaders::ShaderWaveVertex;
use crate::{Interface, InterfaceDrawData};

/// How much larger the picture of jarvis is drawn than its pixels.
pub(crate) const PICTURE_SCALE: f32 = 1.56;

/// Returns where the picture of jarvis lies in the projection: centered at the top.
#[must_use]
pub(crate) fn calculate_place_of_picture_at_top(
    projection_size: IVec2,
    atlas_size: IVec2,
) -> FRect {
    let drawn_size = atlas_size.as_vec2() * PICTURE_SCALE;

    FRect::new(
        (projection_size.as_vec2().x - drawn_size.x) / 2.0,
        14.0,
        drawn_size.x,
        drawn_size.y,
    )
}

/// Copies rows of pixels from a source with a pitch to a destination without one.
pub(crate) fn copy_rows_of_pixels(
    destination: &mut [u8],
    source: &[u8],
    row_size: usize,
    pitch: usize,
    height: usize,
) {
    for row in 0..height {
        let source_row = source.get(row * pitch..row * pitch + row_size);
        let destination_row = destination.get_mut(row * row_size..(row + 1) * row_size);
        if let (Some(source_row), Some(destination_row)) = (source_row, destination_row) {
            destination_row.copy_from_slice(source_row);
        }
    }
}

/// Creates a GPU shader from the WGSL text of a file.
///
/// Returns `None` when the file could not be read, holds no shader code or the GPU refused it.
#[must_use]
pub(crate) fn create_shader_from_file(device: &Gpu, path: &str) -> Option<wgpu::ShaderModule> {
    let shader_code = load_bytes_of_file(path)?;
    if shader_code.is_empty() {
        tracing::error!("jarvis | the shader file {path} holds no shader code");
        return None;
    }

    let Ok(shader_code) = String::from_utf8(shader_code) else {
        tracing::error!("jarvis | the shader file {path} is not UTF-8 text");
        return None;
    };

    let error_scope = device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let result = device
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(path),
            source: wgpu::ShaderSource::Wgsl(shader_code.into()),
        });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!("jarvis | the GPU shader {path} could not be created: {error}");
        return None;
    }

    Some(result)
}

/// Adds the picture of jarvis at the top of the projection to the sprites of the frame.
pub(crate) fn draw_picture_at_top(
    waves: &mut Vec<SpriteInstance>,
    layer_size: IVec2,
    projection_size: IVec2,
    tint: FColor,
) {
    let place_of_the_picture = calculate_place_of_picture_at_top(projection_size, layer_size);

    const ATLAS_INDEX_PICTURE: u32 = 0;
    draw_texture_ex(
        waves,
        ATLAS_INDEX_PICTURE,
        layer_size,
        Vec2::new(place_of_the_picture.x, place_of_the_picture.y),
        PICTURE_SCALE,
        tint,
    );
}

/// Adds a whole atlas layer at a position and a scale to the sprites of the frame.
pub(crate) fn draw_texture_ex(
    instances: &mut Vec<SpriteInstance>,
    atlas_index: u32,
    texture_size: IVec2,
    position: Vec2,
    scale: f32,
    tint: FColor,
) {
    let texture_size_in_floats = texture_size.as_vec2();
    let size = texture_size_in_floats * scale;
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }

    let sprite_instance = create_sprite_instance_from_page(
        FRect::new(0.0, 0.0, texture_size_in_floats.x, texture_size_in_floats.y),
        texture_size,
        FRect::new(position.x, position.y, size.x, size.y),
        0.0,
        tint,
        atlas_index,
    );

    instances.push(sprite_instance);
}

/// Loads a picture and converts it to RGBA bytes.
///
/// Returns `None` when the file could not be read or holds no picture.
#[must_use]
pub(crate) fn load_picture_and_convert_it_to_pixel_format(path: &str) -> Option<image::RgbaImage> {
    let bytes_of_the_picture = load_bytes_of_file(path)?;

    let result = match image::load_from_memory(&bytes_of_the_picture) {
        Ok(picture) => picture.to_rgba8(),
        Err(load_error) => {
            tracing::warn!("jarvis | the picture {path} could not be loaded: {load_error}");
            return None;
        }
    };

    tracing::debug!(
        "jarvis | picture read | {path}, {} by {}",
        result.width(),
        result.height()
    );

    Some(result)
}

/// Writes the uniform blocks of the shaders of the wave pipeline to their GPU buffer, as SDL
/// pushed them to its command buffer.
pub(crate) fn push_shaders_of_pipeline(
    queue: &wgpu::Queue,
    uniform_buffer: &wgpu::Buffer,
    pipeline: &WavePipeline,
) {
    queue.write_buffer(
        uniform_buffer,
        0,
        bytemuck::bytes_of(&pipeline.vertex_shader),
    );
}

/// Draws the picture of jarvis and the interface into the window.
pub(crate) fn render_frame(
    renderer: &mut Renderer,
    gpu_device: &Gpu,
    surface: &wgpu::Surface<'static>,
    surface_configuration: &wgpu::SurfaceConfiguration,
    projection: Mat4,
    interface: Option<&mut Interface>,
    seconds: f32,
) {
    let mut interface_and_draw_data = interface.and_then(|interface| {
        let draw_data = interface.draw_data.take()?;
        Some((interface, draw_data))
    });
    if let Some((interface, draw_data)) = &mut interface_and_draw_data {
        for (id, image_delta) in &draw_data.textures_set {
            interface.renderer.update_texture(
                &gpu_device.device,
                &gpu_device.queue,
                *id,
                image_delta,
            );
        }
    }

    let picture_waves_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.picture.waves_buffer,
        bytemuck::cast_slice(&renderer.picture.waves),
    );

    let swapchain_texture = if surface_configuration.width == 0 || surface_configuration.height == 0
    {
        None
    } else {
        match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(swapchain_texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(swapchain_texture) => Some(swapchain_texture),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&gpu_device.device, surface_configuration);
                None
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => None,
        }
    };

    if let Some(swapchain_texture) = swapchain_texture {
        let view = swapchain_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut command_buffer =
            gpu_device
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("jarvis frame"),
                });

        render_picture_pass(
            renderer,
            gpu_device,
            &mut command_buffer,
            &view,
            picture_waves_uploaded,
            projection,
            seconds,
        );

        let mut command_buffers = match &mut interface_and_draw_data {
            Some((interface, draw_data)) => render_interface_pass(
                interface,
                draw_data,
                gpu_device,
                &mut command_buffer,
                &view,
                [
                    swapchain_texture.texture.width(),
                    swapchain_texture.texture.height(),
                ],
            ),
            None => Vec::new(),
        };

        command_buffers.push(command_buffer.finish());
        let _submission = gpu_device.queue.submit(command_buffers);
        gpu_device.queue.present(swapchain_texture);
    } else {
        let _submission = gpu_device.queue.submit([]);
    }

    if let Some((interface, draw_data)) = interface_and_draw_data {
        for id in &draw_data.textures_free {
            interface.renderer.free_texture(id);
        }
    }
}

/// Draws the interface over the picture in a render pass of its own, at the size of the texture
/// it draws into, and returns the command buffers the interface made to upload its buffers.
#[must_use]
fn render_interface_pass(
    interface: &mut Interface,
    draw_data: &InterfaceDrawData,
    gpu_device: &Gpu,
    command_buffer: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    size_in_pixels: [u32; 2],
) -> Vec<wgpu::CommandBuffer> {
    let screen_descriptor = egui_wgpu::ScreenDescriptor {
        size_in_pixels,
        pixels_per_point: draw_data.pixels_per_point,
    };
    let command_buffers = interface.renderer.update_buffers(
        &gpu_device.device,
        &gpu_device.queue,
        command_buffer,
        &draw_data.primitives,
        &screen_descriptor,
    );

    let mut interface_pass = command_buffer
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jarvis interface"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
        .forget_lifetime();
    interface.renderer.render(
        &mut interface_pass,
        &draw_data.primitives,
        &screen_descriptor,
    );
    command_buffers
}

/// Draws the picture of jarvis in a render pass of its own, which ends when this returns, before
/// the pass of the interface begins.
fn render_picture_pass(
    renderer: &mut Renderer,
    gpu_device: &Gpu,
    command_buffer: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    picture_waves_uploaded: bool,
    projection: Mat4,
    seconds: f32,
) {
    let clear_color = renderer.picture.picture_clear_color;
    let mut picture_pass = command_buffer.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("jarvis picture"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: f64::from(clear_color.r),
                    g: f64::from(clear_color.g),
                    b: f64::from(clear_color.b),
                    a: f64::from(clear_color.a),
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let (true, Some(waves_buffer), Ok(wave_count @ 1..), Ok(index_count)) = (
        picture_waves_uploaded,
        &renderer.picture.waves_buffer.buffer,
        u32::try_from(renderer.picture.waves.len()),
        u32::try_from(QUAD_INDEX_COUNT),
    ) {
        renderer.picture.wave_pipeline = WavePipeline {
            vertex_shader: ShaderWaveVertex::new(projection, seconds),
        };
        let uniform_binding = gpu_device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("jarvis picture wave"),
                layout: &renderer
                    .picture
                    .wave_graphics_pipeline
                    .get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: renderer.picture.uniform_buffer.as_entire_binding(),
                }],
            });
        let atlas_view = renderer
            .atlases
            .texture
            .create_view(&wgpu::TextureViewDescriptor {
                label: Some("jarvis atlas array"),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..wgpu::TextureViewDescriptor::default()
            });
        let atlas_binding = gpu_device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("jarvis atlas array"),
                layout: &renderer
                    .picture
                    .wave_graphics_pipeline
                    .get_bind_group_layout(1),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&atlas_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&renderer.picture.sampler),
                    },
                ],
            });
        picture_pass.set_pipeline(&renderer.picture.wave_graphics_pipeline);
        push_shaders_of_pipeline(
            &gpu_device.queue,
            &renderer.picture.uniform_buffer,
            &renderer.picture.wave_pipeline,
        );
        picture_pass.set_bind_group(0, &uniform_binding, &[]);
        picture_pass.set_bind_group(1, &atlas_binding, &[]);
        bind_quad_and_instances(
            &mut picture_pass,
            &renderer.picture.quad_geometry,
            waves_buffer,
        );
        picture_pass.draw_indexed(0..index_count, 0, 0..wave_count);
    }
}

/// Encodes a picture as PNG and saves it to a file.
///
/// Returns whether the picture is saved.
#[must_use]
pub(crate) fn try_save_picture_as_png(path: &str, surface: &image::RgbaImage) -> bool {
    let mut stream = Cursor::new(Vec::new());
    let encoder = image::codecs::png::PngEncoder::new(&mut stream);
    if let Err(encode_error) = encoder.write_image(
        surface.as_raw(),
        surface.width(),
        surface.height(),
        image::ExtendedColorType::Rgba8,
    ) {
        tracing::warn!("jarvis | the picture {path} could not be encoded as PNG: {encode_error}");
        return false;
    }

    let bytes_of_the_png = stream.into_inner();
    if bytes_of_the_png.is_empty() {
        tracing::warn!("jarvis | the picture {path} was encoded as PNG without bytes");
        return false;
    }

    try_save_bytes_to_file(path, &bytes_of_the_png)
}
