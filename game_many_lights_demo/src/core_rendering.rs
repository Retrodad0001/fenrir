//! Sets up the graphics of the demo and draws the shadows, the lights, the lit floor, the sprites
//! and the text.

use std::sync::Arc;

use fenrir_utils::asset_management::{
    AtlasArray, Pack, SHADER_BINARY_EXTENSION, create_atlas_array, load_code_shader,
};
use fenrir_utils::graphics::{
    ATLAS_FORMAT, BLIT_FILTER, FONT_GLYPH_FIRST, FONT_GLYPH_LAST, FRAME_FORMAT, GPU_BACKENDS, Gpu,
    QUAD_INDEX_COUNT, QUAD_VERTEX_BUFFER_SLOT, QuadGeometry, SAMPLER_ADDRESS_MODE, SAMPLER_FILTER,
    SAMPLER_MIPMAP_MODE, SPRITE_INSTANCE_BUFFER_SLOT, SpriteInstance, SpriteVertexInputs,
    WINDOW_IS_RESIZABLE, bind_quad_and_instances, create_properties_with_debug_name,
    create_quad_geometry, create_sprite_instance_from_page, create_sprite_vertex_layout,
    upload_to_instance_buffer,
};
use fenrir_utils::math::{METER, get_camera_matrix_2d};
use fenrir_utils::random::{DefaultRandomState, get_random_i32_between};
use fenrir_utils::types::{Camera2D, FColor, FRect, IRect};
use glam::{IVec2, Mat2, Mat4, Vec2, Vec3};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::error::OsError;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Icon, Window, WindowAttributes, WindowId};

use crate::GAME_TITLE;
use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::{ATLAS_FILE, frame_of_sprite};
use crate::core_asset_management::load_surface_of_image_from_pack;
use crate::core_game_settings::convert_meters_to_world_units as meters;
use crate::core_graphics::{
    BindingsOfRenderer, CompositePipeline, FontPage, Glyph, GpuFrame, GpuOfGame, OverlayPass,
    RenderConfiguration, Renderer, SurfaceOfWindow, UniformSlot, UniformSlotKind,
    WallPictureUpdate, are_frame_textures_present, create_font_page, fit_frame_textures_to_size,
    read_gpu_of_game,
};
use crate::core_input_frame::{WindowEvents, pump_events_of_window};
use crate::scene_game::{CAVE_HEIGHT_IN_PIXELS, CAVE_WIDTH_IN_PIXELS, LIGHT_MAX, SceneGameLook};
use crate::scene_startup::SceneStartupLook;

/// The cosine of the beam of a light that shines all around.
pub(crate) const ALL_AROUND_BEAM_COSINE: f32 = -1.0;
/// How many pixels of the projection one meter of the world takes.
pub(crate) const PIXELS_PER_METER: i32 = 100;
/// The entry point of every shader.
pub(crate) const SHADER_ENTRY_POINT: &str = "main";
/// How many world units one pixel of the projection takes.
pub(crate) const UNIT_OF_A_PIXEL: i32 = METER / PIXELS_PER_METER;

/// Where the demo draws: into a window it opens, or without a window on the GPU the tests share.
#[derive(Debug)]
pub(crate) enum GraphicsKind<'a, 'gpu> {
    /// A window the event loop opens, with a GPU of its own.
    Window {
        /// The event loop of the window.
        event_loop: &'a mut EventLoop<()>,
        /// The events of the window, which also open it.
        window_events: &'a mut WindowEvents,
    },
    /// No window, on a GPU the demo borrows.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the tests draw without a window, on the GPU they share"
        )
    )]
    Headless(&'gpu Gpu),
}

/// Starts the passes of a frame on its command buffer: every pass draws into the final frame
/// texture; with a window, the texture of the window is acquired to copy the final frame onto at
/// the end of the frame.
///
/// Returns the command buffer back when the frame textures are missing, or the texture of the
/// window cannot be acquired or does not have the size of the frame.
#[must_use = "the command buffer of the frame comes back in the result, and is lost when it is ignored"]
pub(crate) fn acquire_gpu_frame(
    command_buffer: wgpu::CommandEncoder,
    gpu_device: &Gpu,
    surface: Option<&SurfaceOfWindow>,
    frame_size: IVec2,
    world_target: Option<&wgpu::Texture>,
    light_target: Option<&wgpu::Texture>,
    output_texture: Option<&wgpu::Texture>,
) -> Result<GpuFrame, wgpu::CommandEncoder> {
    let swapchain_texture = match surface {
        Some(surface_of_the_window) => {
            let Some(swapchain_texture) =
                acquire_texture_of_surface(gpu_device, surface_of_the_window)
            else {
                return Err(command_buffer);
            };

            let swapchain_size = swapchain_texture.texture.size();
            let swapchain_size = IVec2::new(
                i32::try_from(swapchain_size.width).unwrap_or(i32::MAX),
                i32::try_from(swapchain_size.height).unwrap_or(i32::MAX),
            );
            if swapchain_size != frame_size {
                return Err(command_buffer);
            }

            Some(swapchain_texture)
        }
        None => None,
    };

    if !are_frame_textures_present(world_target, light_target, output_texture) {
        return Err(command_buffer);
    }

    let Some(output_texture) = output_texture else {
        return Err(command_buffer);
    };
    let output_target = output_texture.create_view(&wgpu::TextureViewDescriptor::default());

    Ok(GpuFrame::new(
        command_buffer,
        swapchain_texture,
        output_target,
    ))
}

/// The layer of the atlas in the texture array: the first layer, before the font page.
pub(crate) const ATLAS_INDEX: u32 = 0;

/// Returns the color of a light: its hue turns on by the hue turn from one light to the next.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the ids of the lights stay far below the size where f32 loses whole numbers"
)]
pub(crate) fn calculate_color_of_light(
    light_id: usize,
    light_hue_turn: f32,
    light_saturation: f32,
    light_lightness: f32,
) -> FColor {
    let hue = (light_id as f32 * light_hue_turn).fract();
    let [r, g, b, a] = convert_hsl_to_rgb(hue, light_saturation, light_lightness);

    FColor { r, g, b, a }
}

/// Returns where a line of text lies centered on the projection at a height.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn calculate_place_of_centered_text(
    text: &str,
    y: f32,
    line_height: f32,
    glyphs: &[Glyph],
    projection_size: IVec2,
) -> FRect {
    let mut size_of_the_text = Vec2::new(0.0, line_height);
    for character in text.bytes() {
        let Some(glyph) = read_glyph_of_byte(glyphs, character) else {
            continue;
        };

        size_of_the_text.x += glyph.advance;
    }

    FRect::new(
        (projection_size.x as f32 - size_of_the_text.x) / 2.0,
        y,
        size_of_the_text.x,
        size_of_the_text.y,
    )
}

/// Returns how far every light reaches in pixels: a random reach from one to four times the
/// radius of a light, from the same seed for every world.
#[must_use]
pub(crate) fn calculate_reaches_of_lights() -> [i32; LIGHT_MAX] {
    const LIGHT_REACH_SEED: u64 = 20_260_918;
    let mut generator = DefaultRandomState::new(LIGHT_REACH_SEED);
    const LIGHT_RADIUS: i32 = meters(1.28);
    let light_radius_in_pixels = LIGHT_RADIUS * PIXELS_PER_METER / METER;
    let mut result = [0; LIGHT_MAX];
    for light_reach in &mut result {
        *light_reach = get_random_i32_between(
            light_radius_in_pixels,
            light_radius_in_pixels * 4,
            &mut generator,
        );
    }

    result
}

/// Returns the rectangle of the wall picture a wall covers, cut at the edges of the cave.
#[must_use]
pub(crate) fn calculate_rect_of_wall_in_picture(wall: IRect, cave_size: IVec2, unit: i32) -> IRect {
    let left = (wall.x / unit).max(0).min(cave_size.x);
    let top = (wall.y / unit).max(0).min(cave_size.y);
    let right = (left + wall.w / unit).min(cave_size.x);
    let bottom = (top + wall.h / unit).min(cave_size.y);

    IRect::new(left, top, right - left, bottom - top)
}

/// Returns the matrix from the world to the screen under a camera.
#[must_use]
pub(crate) fn calculate_view_projection(camera: Camera2D, projection: Mat4) -> Mat4 {
    projection * get_camera_matrix_2d(camera)
}

/// Empties the lists of a frame, makes the torches shine all around and empties the uniform data
/// of the composite pipeline.
pub(crate) fn clear_lists_of_renderer(
    light_glows: &mut Vec<SpriteInstance>,
    light_torches: &mut Vec<SpriteInstance>,
    torch_beam_cosine: &mut f32,
    composite_frames: &mut Vec<SpriteInstance>,
    composite_pipeline: &mut CompositePipeline,
    overlay_sprites: &mut Vec<SpriteInstance>,
    overlay_glyphs: &mut Vec<SpriteInstance>,
) {
    light_glows.clear();
    light_torches.clear();
    *torch_beam_cosine = ALL_AROUND_BEAM_COSINE;
    composite_frames.clear();
    *composite_pipeline = CompositePipeline::default();
    overlay_sprites.clear();
    overlay_glyphs.clear();
}

/// Copies the final frame onto the window when there is one, submits the commands of the frame
/// and presents it.
pub(crate) fn copy_output_to_swapchain_and_submit(
    mut gpu_frame: GpuFrame,
    gpu_device: &Gpu,
    surface: Option<&SurfaceOfWindow>,
) {
    if let (Some(swapchain_texture), Some(surface_of_the_window)) =
        (&gpu_frame.swapchain_texture, surface)
    {
        let swapchain_view = swapchain_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        surface_of_the_window.blitter.copy(
            &gpu_device.device,
            &mut gpu_frame.command_buffer,
            &gpu_frame.output_texture,
            &swapchain_view,
        );
    }

    let _submission = gpu_device.queue.submit([gpu_frame.command_buffer.finish()]);
    if let Some(swapchain_texture) = gpu_frame.swapchain_texture {
        gpu_device.queue.present(swapchain_texture);
    }
}

/// Creates the GPU device of the window, which claims the window with its surface.
///
/// Returns `None` when the GPU device could not be created or could not claim the window.
#[must_use]
pub(crate) fn create_gpu_device(window: &Arc<Window>) -> Option<(Gpu, SurfaceOfWindow)> {
    let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    instance_descriptor.backends = GPU_BACKENDS;
    let instance = wgpu::Instance::new(instance_descriptor);
    let surface = match instance.create_surface(Arc::clone(window)) {
        Ok(surface) => surface,
        Err(surface_error) => {
            tracing::error!(
                "many_lights_demo | the GPU device could not claim the window: {surface_error}"
            );
            return None;
        }
    };

    let Some((result, adapter)) = Gpu::new_on_instance(&instance, Some(&surface), GAME_TITLE)
    else {
        tracing::error!("many_lights_demo | the GPU device could not be created");
        return None;
    };

    let capabilities = surface.get_capabilities(&adapter);

    const SURFACE_FORMATS_PREFERRED: [wgpu::TextureFormat; 2] = [
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureFormat::Rgba8Unorm,
    ];
    let format = SURFACE_FORMATS_PREFERRED
        .into_iter()
        .find(|format| capabilities.formats.contains(format))
        .or_else(|| capabilities.formats.first().copied());
    let (Some(format), Some(&alpha_mode)) = (format, capabilities.alpha_modes.first()) else {
        tracing::error!(
            "many_lights_demo | the {} driver takes no surface format of the window",
            adapter.get_info().driver
        );
        return None;
    };

    let size = window.inner_size();

    const WINDOW_PRESENT_MODE: wgpu::PresentMode = wgpu::PresentMode::Fifo;
    let configuration = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: size.width,
        height: size.height,
        present_mode: WINDOW_PRESENT_MODE,
        desired_maximum_frame_latency: 2,
        alpha_mode,
        view_formats: Vec::new(),
    };
    if size.width > 0 && size.height > 0 {
        surface.configure(&result.device, &configuration);
    }

    let blitter = wgpu::util::TextureBlitterBuilder::new(&result.device, format)
        .sample_type(BLIT_FILTER)
        .build();
    let surface_of_the_window = SurfaceOfWindow {
        surface,
        configuration,
        blitter,
    };

    Some((result, surface_of_the_window))
}

/// Creates the wall picture, one byte per pixel of the cave, without walls.
///
/// Returns `None` when its bytes could not be allocated.
#[must_use]
pub(crate) fn create_pixels_of_wall_picture() -> Option<Vec<u8>> {
    let size = CAVE_WIDTH_IN_PIXELS as usize * CAVE_HEIGHT_IN_PIXELS as usize;
    let mut result = Vec::new();
    if let Err(pixels_error) = result.try_reserve_exact(size) {
        tracing::error!("many_lights_demo | the wall picture was not allocated: {pixels_error}");
        return None;
    }

    result.resize(size, 0);

    Some(result)
}

/// Creates the GPU pipeline that draws instances on the unit quad with a vertex and a fragment
/// shader of the pack, with the uniform blocks, textures and storage buffers the shaders read,
/// and a blend state. The fragment shader reads its uniform blocks, its textures with a sampler
/// and its storage buffers by the three fragment counts.
///
/// Returns `None` when a shader is not in the pack or the GPU refused the pipeline.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the bind group layouts wgpu needs"
)]
pub(crate) fn create_quad_pipeline(
    gpu_device: &Gpu,
    name: &str,
    vertex_shader_file: &str,
    fragment_shader_file: &str,
    vertex_uniform_count: u32,
    fragment_uniform_count: u32,
    fragment_sampler_count: u32,
    fragment_storage_buffer_count: u32,
    vertex_inputs: SpriteVertexInputs,
    color_target_format: wgpu::TextureFormat,
    blend_state: wgpu::BlendState,
    asset_pack: &Pack,
    bindings: &BindingsOfRenderer,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    texture_bind_group_layout: &wgpu::BindGroupLayout,
) -> Option<wgpu::RenderPipeline> {
    let vertex_shader = create_shader_from_file(gpu_device, vertex_shader_file, asset_pack)?;
    let fragment_shader = create_shader_from_file(gpu_device, fragment_shader_file, asset_pack)?;

    let fragment_bind_group_layout = match (fragment_sampler_count, fragment_storage_buffer_count) {
        (0, 0) => None,
        (1, 0) => Some(texture_bind_group_layout),
        (2, 0) => Some(&bindings.frame_and_light_bind_group_layout),
        (0, 1) => Some(&bindings.distance_bind_group_layout),
        (sampler_count, storage_buffer_count) => {
            tracing::error!(
                "many_lights_demo | the graphics pipeline {name} reads {sampler_count} samplers and {storage_buffer_count} storage buffers, which no bind group layout holds"
            );
            return None;
        }
    };
    let pipeline_layout =
        gpu_device
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[
                    (vertex_uniform_count > 0).then_some(uniform_bind_group_layout),
                    fragment_bind_group_layout,
                    (fragment_uniform_count > 0).then_some(uniform_bind_group_layout),
                ],
                immediate_size: 0,
            });

    let sprite_vertex_layout = create_sprite_vertex_layout(vertex_inputs);
    let [quad_description, instance_description] = sprite_vertex_layout.buffer_descriptions;
    let quad_attributes = sprite_vertex_layout.wgpu_attributes_of_slot(QUAD_VERTEX_BUFFER_SLOT);
    let instance_attributes =
        sprite_vertex_layout.wgpu_attributes_of_slot(SPRITE_INSTANCE_BUFFER_SLOT);
    let vertex_buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: quad_description.pitch,
            step_mode: quad_description.input_rate,
            attributes: &quad_attributes,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: instance_description.pitch,
            step_mode: instance_description.input_rate,
            attributes: &instance_attributes,
        }),
    ];

    let label = create_properties_with_debug_name(name);
    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let result = gpu_device
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: label.as_deref(),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vertex_shader,
                entry_point: Some(SHADER_ENTRY_POINT),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &vertex_buffers,
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fragment_shader,
                entry_point: Some(SHADER_ENTRY_POINT),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_target_format,
                    blend: Some(blend_state),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!(
            "many_lights_demo | the graphics pipeline {name} could not be created: {error}"
        );
        return None;
    }

    Some(result)
}

/// Creates the sampler of the atlases, the frame textures and the wall picture.
#[must_use]
pub(crate) fn create_sampler(gpu_device: &Gpu) -> wgpu::Sampler {
    let label = create_properties_with_debug_name("many_lights_demo sampler");

    gpu_device.device.create_sampler(&wgpu::SamplerDescriptor {
        label: label.as_deref(),
        address_mode_u: SAMPLER_ADDRESS_MODE,
        address_mode_v: SAMPLER_ADDRESS_MODE,
        address_mode_w: SAMPLER_ADDRESS_MODE,
        mag_filter: SAMPLER_FILTER,
        min_filter: SAMPLER_FILTER,
        mipmap_filter: SAMPLER_MIPMAP_MODE,
        ..wgpu::SamplerDescriptor::default()
    })
}

/// Creates a GPU shader from the WGSL text of a shader in the pack.
///
/// Returns `None` when the pack does not hold the shader, it holds no code or the GPU refused it.
#[must_use]
pub(crate) fn create_shader_from_file(
    gpu_device: &Gpu,
    file: &str,
    asset_pack: &Pack,
) -> Option<wgpu::ShaderModule> {
    let path = determine_shader_path_based_on_file(file);
    let code_of_the_shader = load_code_shader(&path, asset_pack)?;
    if code_of_the_shader.is_empty() {
        tracing::error!("many_lights_demo | the shader {path} has no code");
        return None;
    }

    let Ok(shader_code) = String::from_utf8(code_of_the_shader) else {
        tracing::error!("many_lights_demo | the shader {path} is not UTF-8 text");
        return None;
    };

    let label = create_properties_with_debug_name(&format!("many_lights_demo {file}"));
    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let result = gpu_device
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: label.as_deref(),
            source: wgpu::ShaderSource::Wgsl(shader_code.into()),
        });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!("many_lights_demo | the shader {file} could not be created: {error}");
        return None;
    }

    Some(result)
}

/// Opens the window of the demo in front of the other windows: the event loop opens it while its
/// events are pumped. The events of the window that come while it opens go to the window events.
///
/// Returns `None` when the window could not be created.
#[must_use]
pub(crate) fn create_window(
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    title: &str,
    window_size: IVec2,
    game_version: &str,
) -> Option<Arc<Window>> {
    /// Opens the window when winit resumes, and hands the events of the window to the window
    /// events.
    #[derive(Debug)]
    struct WindowOpener<'a> {
        /// The attributes of the window to create when winit resumes.
        attributes_of_the_window: Option<WindowAttributes>,
        /// The window winit created, or why it could not.
        window: Option<Result<Arc<Window>, OsError>>,
        /// The window events the events of the window go to.
        window_events: &'a mut WindowEvents,
    }

    impl ApplicationHandler for WindowOpener<'_> {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if let Some(attributes_of_the_window) = self.attributes_of_the_window.take() {
                self.window = Some(
                    event_loop
                        .create_window(attributes_of_the_window)
                        .map(Arc::new),
                );
            }
        }

        fn window_event(
            &mut self,
            _event_loop: &ActiveEventLoop,
            _window_id: WindowId,
            event: WindowEvent,
        ) {
            self.window_events.events.push(event);
        }
    }

    let (Ok(width), Ok(height)) = (u32::try_from(window_size.x), u32::try_from(window_size.y))
    else {
        tracing::error!(
            "many_lights_demo | the window could not be created: the size {window_size} is negative"
        );
        return None;
    };

    let mut window_opener = WindowOpener {
        attributes_of_the_window: Some(
            Window::default_attributes()
                .with_title(format!("{title} {game_version}"))
                .with_inner_size(PhysicalSize::new(width, height))
                .with_resizable(WINDOW_IS_RESIZABLE),
        ),
        window: None,
        window_events,
    };
    while window_opener.window.is_none() {
        if !pump_events_of_window(event_loop, &mut window_opener) {
            tracing::error!("many_lights_demo | the window could not be created: winit stopped");
            return None;
        }
    }

    let result = match window_opener.window {
        Some(Ok(window)) => window,
        Some(Err(window_error)) => {
            tracing::error!("many_lights_demo | the window could not be created: {window_error}");
            return None;
        }
        None => return None,
    };

    result.focus_window();

    if result.is_minimized() == Some(true) {
        result.set_minimized(false);
    }

    Some(result)
}

/// Returns the render configuration of the demo before its window and its GPU exist: the
/// projection, the shadow map and the look of the scenes.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn describe_render_configuration<'gpu>() -> RenderConfiguration<'gpu> {
    const DEPTH_OFFSET: f32 = 1.0;
    const DEPTH_SCALE: f32 = 0.02;
    const PROJECTION_SIZE: IVec2 = IVec2::new(1920, 1080);
    const SHADOW_DIRECTION_COUNT: u32 = 256;
    const TITLE_COLOR: FColor = FColor {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    RenderConfiguration::new(
        PROJECTION_SIZE,
        FColor::new(0.0, 0.0, 0.0, 0.0),
        SHADOW_DIRECTION_COUNT,
        SceneStartupLook::new(
            "many lights demo",
            TITLE_COLOR,
            260.0,
            "start demo",
            FColor::new(1.0, 1.0, 1.0, 0.45),
            FColor::new(1.0, 0.85, 0.35, 1.0),
        ),
        SceneGameLook::new(
            FColor::new(0.5, 0.5, 0.5, 1.0),
            0.125,
            25.0_f32.to_radians(),
            0.618_034,
            1.0,
            0.5,
        ),
        None,
        None,
        FontPage::default(),
        FRect::default(),
        glam::camera::rh::proj::directx::orthographic(
            0.0,
            PROJECTION_SIZE.x as f32,
            PROJECTION_SIZE.y as f32,
            0.0,
            -1.0,
            1.0,
        ) * Mat4::from_scale(Vec3::new(1.0, 1.0, DEPTH_SCALE))
            * Mat4::from_translation(Vec3::new(0.0, 0.0, DEPTH_OFFSET)),
    )
}

/// Returns the path of a shader in the pack.
#[must_use]
pub(crate) fn determine_shader_path_based_on_file(file: &str) -> String {
    const SHADER_DIRECTORY: &str = "shaders/";
    format!("{SHADER_DIRECTORY}{file}{SHADER_BINARY_EXTENSION}")
}

/// Draws the instances of a list on the unit quad.
pub(crate) fn draw_instances_of_list(
    render_pass: &mut wgpu::RenderPass<'_>,
    quad_geometry: &QuadGeometry,
    instance_buffer: Option<&wgpu::Buffer>,
    instance_count: usize,
) {
    let Some(instance_buffer) = instance_buffer else {
        return;
    };
    let (Ok(index_count), Ok(instance_count)) = (
        u32::try_from(QUAD_INDEX_COUNT),
        u32::try_from(instance_count),
    ) else {
        return;
    };

    bind_quad_and_instances(render_pass, quad_geometry, instance_buffer);
    render_pass.draw_indexed(0..index_count, 0, 0..instance_count);
}

/// Adds the glyphs of a line of text from a position to a list.
pub(crate) fn draw_text(
    instances: &mut Vec<SpriteInstance>,
    text: &str,
    position: Vec2,
    tint: FColor,
    layer_size: IVec2,
    font_page_glyphs: &[Glyph],
) {
    let mut pen_x = position.x;
    for character in text.bytes() {
        let Some(glyph) = read_glyph_of_byte(font_page_glyphs, character) else {
            continue;
        };

        const FONT_INDEX: u32 = ATLAS_INDEX + 1;
        draw_texture_rec(
            instances,
            FONT_INDEX,
            layer_size,
            glyph.page,
            Vec2::new(pen_x + glyph.offset.x, position.y + glyph.offset.y),
            tint,
        );
        pen_x += glyph.advance;
    }
}

/// Adds a rectangle of an atlas layer drawn over a destination, turned in degrees around the
/// origin, to a list.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the corner is found as the Odin procedure finds it"
)]
pub(crate) fn draw_texture_pro(
    instances: &mut Vec<SpriteInstance>,
    atlas_index: u32,
    texture_size: IVec2,
    source: FRect,
    dest: FRect,
    origin: Vec2,
    rotation: f32,
    tint: FColor,
) {
    if dest.w <= 0.0 || dest.h <= 0.0 {
        return;
    }

    let turn = rotation.to_radians();
    let mut corner = Vec2::new(dest.x, dest.y) - origin;
    if rotation != 0.0 {
        let half_size = Vec2::new(dest.w, dest.h) * 0.5;
        let center = Vec2::new(dest.x, dest.y) + Mat2::from_angle(turn) * (half_size - origin);
        corner = center - half_size;
    }

    let sprite_instance = create_sprite_instance_from_page(
        source,
        texture_size,
        FRect::new(corner.x, corner.y, dest.w, dest.h),
        turn,
        tint,
        atlas_index,
    );

    instances.push(sprite_instance);
}

/// Adds a rectangle of an atlas layer drawn at its own size at a position to a list.
pub(crate) fn draw_texture_rec(
    instances: &mut Vec<SpriteInstance>,
    atlas_index: u32,
    texture_size: IVec2,
    source: FRect,
    position: Vec2,
    tint: FColor,
) {
    draw_texture_pro(
        instances,
        atlas_index,
        texture_size,
        source,
        FRect::new(position.x, position.y, source.w.abs(), source.h.abs()),
        Vec2::new(0.0, 0.0),
        0.0,
        tint,
    );
}

/// Draws the walls into the wall picture.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the largest value of a color channel is 255, which fits a byte"
)]
pub(crate) fn draw_walls_into_picture(
    walls: &[IRect],
    cave_size: IVec2,
    unit: i32,
    pixels: &mut [u8],
    color_component_max: f32,
) {
    let wall_pixel = color_component_max as u8;
    for wall in walls {
        fill_rect_of_picture(
            calculate_rect_of_wall_in_picture(*wall, cave_size, unit),
            cave_size.x,
            pixels,
            wall_pixel,
        );
    }
}

/// Fills a rectangle of a picture with one byte per pixel.
#[expect(
    clippy::cast_sign_loss,
    reason = "a rectangle of the wall picture lies inside the picture, so it has no negative place or size"
)]
pub(crate) fn fill_rect_of_picture(
    irect_picture: IRect,
    picture_width: i32,
    pixels: &mut [u8],
    pixel: u8,
) {
    let width = picture_width.max(0) as usize;
    for row in irect_picture.y.max(0)..irect_picture.y + irect_picture.h {
        let first = row as usize * width + irect_picture.x.max(0) as usize;
        let last = first + irect_picture.w.max(0) as usize;
        if let Some(pixels_of_the_row) = pixels.get_mut(first..last) {
            pixels_of_the_row.fill(pixel);
        }
    }
}

/// Writes the uniform blocks of the vertex and the fragment shader of a pipeline to the GPU
/// buffers of their slots; a shader that reads no uniform block has none to write.
pub(crate) fn push_shaders_of_pipeline(
    queue: &wgpu::Queue,
    vertex_uniform_slot: Option<&UniformSlot>,
    bytes_vertex_shader: &[u8],
    fragment_uniform_slot: Option<&UniformSlot>,
    bytes_fragment_shader: &[u8],
) {
    if let Some(uniform_slot) = vertex_uniform_slot
        && !bytes_vertex_shader.is_empty()
    {
        queue.write_buffer(&uniform_slot.buffer, 0, bytes_vertex_shader);
    }

    if let Some(uniform_slot) = fragment_uniform_slot
        && !bytes_fragment_shader.is_empty()
    {
        queue.write_buffer(&uniform_slot.buffer, 0, bytes_fragment_shader);
    }
}

/// Returns the glyph of a character, or `None` when the font atlases do not hold it.
#[must_use]
pub(crate) fn read_glyph_of_byte(glyphs: &[Glyph], character: u8) -> Option<Glyph> {
    let character = u32::from(character);
    if !(FONT_GLYPH_FIRST..=FONT_GLYPH_LAST).contains(&character) {
        return None;
    }

    let index = usize::try_from(character - FONT_GLYPH_FIRST).ok()?;

    glyphs.get(index).copied()
}

/// Returns the uniform slot of a kind.
#[must_use]
pub(crate) fn read_uniform_slot(
    bindings: &BindingsOfRenderer,
    uniform_slot_kind: UniformSlotKind,
) -> Option<&UniformSlot> {
    bindings
        .uniform_slots
        .iter()
        .find(|uniform_slot| uniform_slot.kind == uniform_slot_kind)
}

/// Draws the sprites and the glyphs of the overlay into the final frame texture. A pass that
/// clears the final frame texture runs also without sprites and glyphs.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU and the uniform slot wgpu needs"
)]
pub(crate) fn run_overlay_pass(
    gpu_frame: &mut GpuFrame,
    overlay: &OverlayPass,
    atlas_binding: Option<&wgpu::BindGroup>,
    quad_geometry: Option<&QuadGeometry>,
    load_op: wgpu::LoadOp<wgpu::Color>,
    sprites_uploaded: bool,
    glyphs_uploaded: bool,
    gpu_device: &Gpu,
    uniform_slot: Option<&UniformSlot>,
) {
    let sprites_drawn = sprites_uploaded && !overlay.sprites.is_empty();
    let glyphs_drawn = glyphs_uploaded && !overlay.glyphs.is_empty();
    if !matches!(load_op, wgpu::LoadOp::Clear(_)) && !sprites_drawn && !glyphs_drawn {
        return;
    }

    let mut overlay_pass =
        gpu_frame
            .command_buffer
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("many_lights_demo overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &gpu_frame.output_texture,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: load_op,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

    let (Some(render_pipeline), Some(atlas_binding), Some(quad_geometry), Some(uniform_slot)) = (
        overlay.render_pipeline.as_ref(),
        atlas_binding,
        quad_geometry,
        uniform_slot,
    ) else {
        return;
    };

    if sprites_drawn || glyphs_drawn {
        push_shaders_of_pipeline(
            &gpu_device.queue,
            Some(uniform_slot),
            bytemuck::bytes_of(&overlay.pipeline.vertex_shader),
            None,
            bytemuck::bytes_of(&overlay.pipeline.fragment_shader),
        );
        overlay_pass.set_pipeline(render_pipeline);
        overlay_pass.set_bind_group(0, &uniform_slot.bind_group, &[]);
        overlay_pass.set_bind_group(1, atlas_binding, &[]);
    }

    if sprites_drawn {
        draw_instances_of_list(
            &mut overlay_pass,
            quad_geometry,
            overlay.sprites_buffer.buffer.as_ref(),
            overlay.sprites.len(),
        );
    }

    if glyphs_drawn {
        draw_instances_of_list(
            &mut overlay_pass,
            quad_geometry,
            overlay.glyphs_buffer.buffer.as_ref(),
            overlay.glyphs.len(),
        );
    }
}

/// Sets the icon of the window to a sprite frame of an atlas, scaled to the size of the icon.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the sprite frames are whole pixels of their atlases"
)]
pub(crate) fn set_icon_of_window(
    atlas_surface: &image::RgbaImage,
    window: &Window,
    icon_sprite: AtlasSpriteKind,
    icon_size: u32,
    icon_scale_mode: image::imageops::FilterType,
) {
    let frect_icon_sprite = frame_of_sprite(icon_sprite);
    let sprite_of_the_icon = image::imageops::crop_imm(
        atlas_surface,
        frect_icon_sprite.x as i32 as u32,
        frect_icon_sprite.y as i32 as u32,
        frect_icon_sprite.w as i32 as u32,
        frect_icon_sprite.h as i32 as u32,
    )
    .to_image();
    let icon_surface =
        image::imageops::resize(&sprite_of_the_icon, icon_size, icon_size, icon_scale_mode);
    match Icon::from_rgba(icon_surface.into_raw(), icon_size, icon_size) {
        Ok(icon) => window.set_window_icon(Some(icon)),
        Err(icon_error) => {
            tracing::warn!(
                "many_lights_demo | the sprite {icon_sprite:?} could not be drawn into the icon: {icon_error}"
            );
        }
    }
}

/// Loads the atlas of the pack and creates the font page, uploads both as the layers of one
/// texture array, and finds where the start item lies. With a window, the icon of the window is
/// set from a sprite frame.
///
/// Returns whether the atlases are created.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn try_create_atlases(
    atlases: &mut Option<AtlasArray>,
    window: Option<&Window>,
    gpu_device: &Gpu,
    font_page: &mut FontPage,
    start_text: &str,
    projection_size: IVec2,
    frect_start_item: &mut FRect,
    asset_pack: &Pack,
) -> bool {
    let Some(atlas_surface) = load_surface_of_image_from_pack(ATLAS_FILE, asset_pack) else {
        return false;
    };

    if let Some(window) = window {
        const ICON_SPRITE: AtlasSpriteKind = AtlasSpriteKind::Ball0;
        const ICON_SIZE: u32 = 64;
        const ICON_SCALE_MODE: image::imageops::FilterType = image::imageops::FilterType::Nearest;
        set_icon_of_window(
            &atlas_surface,
            window,
            ICON_SPRITE,
            ICON_SIZE,
            ICON_SCALE_MODE,
        );
    }

    let mut surfaces_atlases = Vec::with_capacity(2);
    surfaces_atlases.push(atlas_surface);

    let mut surface_font_page = None;

    const FONT_PATH: &str = "fonts/pixantiqua.ttf";
    const FONT_SIZE: f32 = 48.0;
    const FONT_PAGE_WIDTH: i32 = 512;
    const FONT_PAGE_PADDING: i32 = 1;
    const FONT_PAGE_LEADING: f32 = 1.15;
    let Some(font_page_of_the_font) = create_font_page(
        FONT_PATH,
        FONT_SIZE,
        FONT_PAGE_WIDTH,
        FONT_PAGE_PADDING,
        FONT_PAGE_LEADING,
        asset_pack,
        &mut surface_font_page,
    ) else {
        return false;
    };

    *font_page = font_page_of_the_font;

    if let Some(surface) = surface_font_page {
        surfaces_atlases.push(surface);
    }

    let surfaces: Vec<image::DynamicImage> = surfaces_atlases
        .into_iter()
        .map(image::DynamicImage::ImageRgba8)
        .collect();
    let atlas_array = create_atlas_array(
        gpu_device,
        &surfaces,
        ATLAS_FORMAT,
        "many_lights_demo atlas array",
    );

    let Some(atlas_array) = atlas_array else {
        return false;
    };

    *atlases = Some(atlas_array);

    const START_Y: f32 = 440.0;
    *frect_start_item = calculate_place_of_centered_text(
        start_text,
        START_Y,
        font_page.line_height,
        &font_page.glyphs,
        projection_size,
    );

    true
}

/// Creates the pipelines of the lights, the lighting and the overlay.
///
/// Returns whether every pipeline is created.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "the pipelines, and the bindings and the layouts of the set-up that they are created with"
)]
pub(crate) fn try_create_pipelines(
    light_pipeline: &mut Option<wgpu::RenderPipeline>,
    composite_pipeline: &mut Option<wgpu::RenderPipeline>,
    overlay_pipeline: &mut Option<wgpu::RenderPipeline>,
    gpu_device: &Gpu,
    light_format: wgpu::TextureFormat,
    asset_pack: &Pack,
    bindings: &BindingsOfRenderer,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    texture_bind_group_layout: &wgpu::BindGroupLayout,
) -> bool {
    let output_format = FRAME_FORMAT;

    const LIGHT_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 4, 5]);
    const ADDITIVE_BLEND_COMPONENT: wgpu::BlendComponent = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    const ADDITIVE_BLEND_STATE: wgpu::BlendState = wgpu::BlendState {
        color: ADDITIVE_BLEND_COMPONENT,
        alpha: ADDITIVE_BLEND_COMPONENT,
    };
    let Some(light_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "many_lights_demo pipeline light",
        "light_vertex",
        "light_fragment",
        1,
        1,
        0,
        1,
        LIGHT_VERTEX_INPUTS,
        light_format,
        ADDITIVE_BLEND_STATE,
        asset_pack,
        bindings,
        uniform_bind_group_layout,
        texture_bind_group_layout,
    ) else {
        return false;
    };

    *light_pipeline = Some(light_pipeline_created);

    const COMPOSITE_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 3]);
    const ALPHA_BLEND_COMPONENT: wgpu::BlendComponent = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    const ALPHA_BLEND_STATE: wgpu::BlendState = wgpu::BlendState {
        color: ALPHA_BLEND_COMPONENT,
        alpha: ALPHA_BLEND_COMPONENT,
    };
    let Some(composite_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "many_lights_demo pipeline composite",
        "lighting_vertex",
        "lighting_fragment",
        0,
        1,
        2,
        0,
        COMPOSITE_VERTEX_INPUTS,
        output_format,
        ALPHA_BLEND_STATE,
        asset_pack,
        bindings,
        uniform_bind_group_layout,
        texture_bind_group_layout,
    ) else {
        return false;
    };

    *composite_pipeline = Some(composite_pipeline_created);

    const OVERLAY_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 3, 4, 5, 6]);
    let Some(overlay_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "many_lights_demo pipeline overlay",
        "sprite_vertex",
        "sprite_fragment",
        1,
        0,
        1,
        0,
        OVERLAY_VERTEX_INPUTS,
        output_format,
        ALPHA_BLEND_STATE,
        asset_pack,
        bindings,
        uniform_bind_group_layout,
        texture_bind_group_layout,
    ) else {
        return false;
    };

    *overlay_pipeline = Some(overlay_pipeline_created);

    true
}

/// Creates the compute pipeline of the shadow map and the distance buffer it writes, one row of
/// directions for every light.
///
/// Returns whether both are created.
#[must_use]
pub(crate) fn try_create_shadow_map(
    pipeline: &mut Option<wgpu::ComputePipeline>,
    distance_buffer: &mut Option<wgpu::Buffer>,
    gpu_device: &Gpu,
    shadow_direction_count: u32,
    asset_pack: &Pack,
    bindings: &BindingsOfRenderer,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
) -> bool {
    let Some(compute_shader) =
        create_shader_from_file(gpu_device, "shadow_map_compute", asset_pack)
    else {
        return false;
    };

    let label_pipeline = create_properties_with_debug_name("many_lights_demo shadow map");
    let pipeline_layout =
        gpu_device
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: label_pipeline.as_deref(),
                bind_group_layouts: &[
                    Some(&bindings.shadow_bind_group_layout),
                    Some(&bindings.shadow_distance_bind_group_layout),
                    Some(uniform_bind_group_layout),
                ],
                immediate_size: 0,
            });
    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let pipeline_created =
        gpu_device
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: label_pipeline.as_deref(),
                layout: Some(&pipeline_layout),
                module: &compute_shader,
                entry_point: Some(SHADER_ENTRY_POINT),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!("many_lights_demo | the compute pipeline could not be created: {error}");
        return false;
    }

    *pipeline = Some(pipeline_created);

    let direction_rows = u64::try_from(LIGHT_MAX).unwrap_or(0) * u64::from(shadow_direction_count);
    let label_buffer = create_properties_with_debug_name("many_lights_demo shadow distances");
    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let distance_buffer_created = gpu_device.device.create_buffer(&wgpu::BufferDescriptor {
        label: label_buffer.as_deref(),
        size: direction_rows * size_of::<f32>() as u64,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!(
            "many_lights_demo | the buffer of the shadow distances could not be created: {error}"
        );
        return false;
    }

    *distance_buffer = Some(distance_buffer_created);

    true
}

/// Makes the frame textures the size of the window in pixels, or without a window the size of
/// the projection.
///
/// Returns whether the textures have the size.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the size of the projection without a window"
)]
pub(crate) fn try_fit_frame_textures_to_window(
    world_target: &mut Option<wgpu::Texture>,
    light_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    window: Option<&Window>,
    gpu_device: &Gpu,
    light_format: wgpu::TextureFormat,
    projection_size: IVec2,
) -> bool {
    let window_pixel_size = window.map_or(projection_size, |window| {
        let size = window.inner_size();
        IVec2::new(
            i32::try_from(size.width).unwrap_or(0),
            i32::try_from(size.height).unwrap_or(0),
        )
    });

    fit_frame_textures_to_size(
        world_target,
        light_target,
        output_texture,
        frame_size,
        gpu_device,
        light_format,
        window_pixel_size,
    )
}

/// Opens the window and its GPU device, or takes the GPU of the tests, and creates the pipelines,
/// the shadow map, the atlases, the sampler, the quad and the frame textures.
///
/// Returns whether the graphics are set up.
#[must_use]
pub(crate) fn try_set_up_graphics<'gpu>(
    render_configuration: &mut RenderConfiguration<'gpu>,
    renderer: &mut Renderer,
    game_version: &str,
    asset_pack: &Pack,
    graphics_kind: GraphicsKind<'_, 'gpu>,
) -> bool {
    match graphics_kind {
        GraphicsKind::Window {
            event_loop,
            window_events,
        } => {
            const TITLE: &str = "many lights demo";
            let Some(window) = create_window(
                event_loop,
                window_events,
                TITLE,
                render_configuration.projection_size,
                game_version,
            ) else {
                return false;
            };

            render_configuration.window = Some(Arc::clone(&window));

            let Some((gpu_device, surface_of_the_window)) = create_gpu_device(&window) else {
                return false;
            };

            render_configuration.surface = Some(surface_of_the_window);
            render_configuration.gpu_device = Some(GpuOfGame::Owned(Box::new(gpu_device)));
        }
        GraphicsKind::Headless(gpu_device) => {
            render_configuration.gpu_device = Some(GpuOfGame::Shared(gpu_device));
        }
    }

    let Some(gpu_of_the_game) = &render_configuration.gpu_device else {
        return false;
    };
    let gpu_device = read_gpu_of_game(gpu_of_the_game);

    let (bindings, uniform_bind_group_layout, texture_bind_group_layout) =
        create_bindings_of_renderer(gpu_device);
    if !try_create_pipelines(
        &mut renderer.light.render_pipeline,
        &mut renderer.composite.render_pipeline,
        &mut renderer.overlay.render_pipeline,
        gpu_device,
        renderer.light.light_format,
        asset_pack,
        &bindings,
        &uniform_bind_group_layout,
        &texture_bind_group_layout,
    ) || !try_create_shadow_map(
        &mut renderer.shadow.pipeline,
        &mut renderer.shadow.distance_buffer,
        gpu_device,
        render_configuration.shadow_direction_count,
        asset_pack,
        &bindings,
        &uniform_bind_group_layout,
    ) || !try_create_atlases(
        &mut renderer.atlases,
        render_configuration.window.as_deref(),
        gpu_device,
        &mut render_configuration.font_page,
        render_configuration.scene_startup_look.start_text,
        render_configuration.projection_size,
        &mut render_configuration.frect_start_item,
        asset_pack,
    ) {
        renderer.bindings = Some(bindings);
        return false;
    }

    renderer.bindings = Some(bindings);

    let sampler = create_sampler(gpu_device);
    if let (Some(bindings), Some(atlases)) = (&mut renderer.bindings, &renderer.atlases) {
        bindings.atlas_bind_group = Some(create_texture_bind_group(
            gpu_device,
            &texture_bind_group_layout,
            &atlases.texture,
            &sampler,
            "many_lights_demo atlas array",
        ));
    }
    renderer.sampler = Some(sampler);

    let Some(quad_geometry) = create_quad_geometry(gpu_device, "many_lights_demo quad") else {
        return false;
    };

    renderer.quad_geometry = Some(quad_geometry);

    try_fit_frame_textures_to_window(
        &mut renderer.world.target,
        &mut renderer.light.target,
        &mut renderer.output_texture,
        &mut renderer.frame_size,
        render_configuration.window.as_deref(),
        gpu_device,
        renderer.light.light_format,
        render_configuration.projection_size,
    )
}

/// Brings the wall picture up to date with the walls of the world: draws it whole when asked or
/// when the count of the walls changed, and else only the walls that moved, whose regions it
/// marks to upload.
///
/// Returns whether the wall picture was drawn whole.
#[must_use]
pub(crate) fn update_wall_picture_with_walls_of_world(
    walls: &[IRect],
    whole_picture: bool,
    wall_pixels: &mut [u8],
    wall_picture_update: &mut WallPictureUpdate,
    color_component_max: f32,
) -> bool {
    let cave_size = IVec2::new(CAVE_WIDTH_IN_PIXELS, CAVE_HEIGHT_IN_PIXELS);
    wall_picture_update.region_count = 0;
    let result = whole_picture || walls.len() != wall_picture_update.wall_count_in_the_picture;
    if result {
        wall_pixels.fill(0);
        draw_walls_into_picture(
            walls,
            cave_size,
            UNIT_OF_A_PIXEL,
            wall_pixels,
            color_component_max,
        );
    } else {
        let walls_in_the_picture = wall_picture_update
            .walls_in_the_picture
            .get(..wall_picture_update.wall_count_in_the_picture)
            .unwrap_or_default();
        let mut region_count = 0;
        for (wall, wall_in_the_picture) in walls.iter().zip(walls_in_the_picture) {
            if wall == wall_in_the_picture {
                continue;
            }

            let irect_before =
                calculate_rect_of_wall_in_picture(*wall_in_the_picture, cave_size, UNIT_OF_A_PIXEL);
            fill_rect_of_picture(irect_before, cave_size.x, wall_pixels, 0);
            let irect_after = calculate_rect_of_wall_in_picture(*wall, cave_size, UNIT_OF_A_PIXEL);
            let left = irect_before.x.min(irect_after.x);
            let top = irect_before.y.min(irect_after.y);
            let right = (irect_before.x + irect_before.w).max(irect_after.x + irect_after.w);
            let bottom = (irect_before.y + irect_before.h).max(irect_after.y + irect_after.h);
            if let Some(region) = wall_picture_update.regions_to_upload.get_mut(region_count) {
                *region = IRect::new(left, top, right - left, bottom - top);
            }
            region_count += 1;
        }

        if region_count > 0 {
            draw_walls_into_picture(
                walls,
                cave_size,
                UNIT_OF_A_PIXEL,
                wall_pixels,
                color_component_max,
            );
        }

        wall_picture_update.region_count = region_count;
    }

    for (wall_in_the_picture, wall) in wall_picture_update
        .walls_in_the_picture
        .iter_mut()
        .zip(walls)
    {
        *wall_in_the_picture = *wall;
    }

    wall_picture_update.wall_count_in_the_picture = walls.len();

    result
}

/// Uploads the sprites and the glyphs of the overlay to their GPU buffers.
///
/// Returns whether the sprites and whether the glyphs were uploaded.
#[must_use]
pub(crate) fn upload_lists_of_overlay_pass(
    gpu_device: &Gpu,
    overlay: &mut OverlayPass,
) -> (bool, bool) {
    let sprites_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut overlay.sprites_buffer,
        bytemuck::cast_slice(&overlay.sprites),
    );
    let glyphs_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut overlay.glyphs_buffer,
        bytemuck::cast_slice(&overlay.glyphs),
    );

    (sprites_uploaded, glyphs_uploaded)
}

/// Configures the surface of the window at a size.
pub(crate) fn configure_surface_of_window(
    gpu_device: &Gpu,
    surface_of_the_window: &mut SurfaceOfWindow,
    size: IVec2,
) {
    let (Ok(width), Ok(height)) = (u32::try_from(size.x), u32::try_from(size.y)) else {
        return;
    };
    if width == 0 || height == 0 {
        return;
    }

    surface_of_the_window.configuration.width = width;
    surface_of_the_window.configuration.height = height;
    surface_of_the_window
        .surface
        .configure(&gpu_device.device, &surface_of_the_window.configuration);
}

/// Returns the color of wgpu of a color.
#[must_use]
pub(crate) const fn convert_fcolor_to_wgpu_color(color: FColor) -> wgpu::Color {
    wgpu::Color {
        r: color.r as f64,
        g: color.g as f64,
        b: color.b as f64,
        a: color.a as f64,
    }
}

/// Creates the bind group of the frame texture and the light texture, each as an array of one
/// layer with the sampler.
#[must_use]
pub(crate) fn create_frame_and_light_bind_group(
    gpu_device: &Gpu,
    layout: &wgpu::BindGroupLayout,
    world_target: &wgpu::Texture,
    light_target: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let view_of_the_array = wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..wgpu::TextureViewDescriptor::default()
    };
    let world_target_view = world_target.create_view(&view_of_the_array);
    let light_target_view = light_target.create_view(&view_of_the_array);

    gpu_device
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("many_lights_demo frame and light textures"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&world_target_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&light_target_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
}

/// Creates the bind group of a texture, as an array of layers, and the sampler.
#[must_use]
pub(crate) fn create_texture_bind_group(
    gpu_device: &Gpu,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
    sampler: &wgpu::Sampler,
    name: &str,
) -> wgpu::BindGroup {
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some(name),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..wgpu::TextureViewDescriptor::default()
    });

    gpu_device
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
}

/// Creates the bind group of a buffer as the only binding of a layout.
#[must_use]
pub(crate) fn create_buffer_bind_group(
    gpu_device: &Gpu,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    name: &str,
) -> wgpu::BindGroup {
    gpu_device
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
}

/// Returns the texture of the surface of the window to draw the frame on.
///
/// Returns `None` when the surface has no size or no texture can be acquired; when the surface
/// is outdated or lost, it is configured again for the next frame.
#[must_use]
fn acquire_texture_of_surface(
    gpu_device: &Gpu,
    surface_of_the_window: &SurfaceOfWindow,
) -> Option<wgpu::SurfaceTexture> {
    let configuration = &surface_of_the_window.configuration;
    if configuration.width == 0 || configuration.height == 0 {
        return None;
    }

    match surface_of_the_window.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(surface_texture)
        | wgpu::CurrentSurfaceTexture::Suboptimal(surface_texture) => Some(surface_texture),
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            surface_of_the_window
                .surface
                .configure(&gpu_device.device, configuration);
            None
        }
        wgpu::CurrentSurfaceTexture::Timeout
        | wgpu::CurrentSurfaceTexture::Occluded
        | wgpu::CurrentSurfaceTexture::Validation => None,
    }
}

/// Returns the red, green, blue and alpha of a color of a hue, a saturation and a lightness, each
/// from 0 to 1, as the HSL formula of the Odin core library computes it. The alpha is 1.
#[must_use]
#[expect(
    clippy::many_single_char_names,
    reason = "the names of the hue, the saturation, the lightness and their helpers of the HSL formula of the Odin core library"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin core library multiplies and adds in two steps, which round apart; a fused multiply-add rounds once and gives other colors"
)]
fn convert_hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 4] {
    let hue_to_rgb = |p: f32, q: f32, t: f32| -> f32 {
        let mut t = t;
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }

        if t < 1.0 / 6.0 {
            return p + (q - p) * 6.0 * t;
        }
        if t < 1.0 / 2.0 {
            return q;
        }
        if t < 2.0 / 3.0 {
            return p + (q - p) * 6.0 * (2.0 / 3.0 - t);
        }

        p
    };

    if s == 0.0 {
        return [l, l, l, 1.0];
    }

    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;

    [
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0),
        1.0,
    ]
}

/// Creates the layouts and the uniform slots the pipelines share.
///
/// Returns the bindings of the renderer, the layout of a uniform block (at group 0 for a vertex
/// shader and at group 2 for a fragment or a compute shader) and the layout of one texture array
/// and its sampler of a fragment shader (at group 1), which only the set-up reads.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the layouts the pipelines share are created in one place"
)]
fn create_bindings_of_renderer(
    gpu_device: &Gpu,
) -> (
    BindingsOfRenderer,
    wgpu::BindGroupLayout,
    wgpu::BindGroupLayout,
) {
    let device = &gpu_device.device;
    let entry_of_binding = |binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType| {
        wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        }
    };
    let uniform_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("many_lights_demo uniform block"),
            entries: &[entry_of_binding(
                0,
                wgpu::ShaderStages::VERTEX
                    | wgpu::ShaderStages::FRAGMENT
                    | wgpu::ShaderStages::COMPUTE,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )],
        });

    const FILTERABLE_TEXTURE_ARRAY: wgpu::BindingType = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    const FILTERING_SAMPLER: wgpu::BindingType =
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let texture_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("many_lights_demo texture array"),
            entries: &[
                entry_of_binding(0, wgpu::ShaderStages::FRAGMENT, FILTERABLE_TEXTURE_ARRAY),
                entry_of_binding(1, wgpu::ShaderStages::FRAGMENT, FILTERING_SAMPLER),
            ],
        });
    let frame_and_light_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("many_lights_demo frame and light textures"),
            entries: &[
                entry_of_binding(0, wgpu::ShaderStages::FRAGMENT, FILTERABLE_TEXTURE_ARRAY),
                entry_of_binding(1, wgpu::ShaderStages::FRAGMENT, FILTERING_SAMPLER),
                entry_of_binding(2, wgpu::ShaderStages::FRAGMENT, FILTERABLE_TEXTURE_ARRAY),
                entry_of_binding(3, wgpu::ShaderStages::FRAGMENT, FILTERING_SAMPLER),
            ],
        });
    let distance_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("many_lights_demo shadow distances of the lights"),
            entries: &[entry_of_binding(
                0,
                wgpu::ShaderStages::FRAGMENT,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )],
        });
    let shadow_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("many_lights_demo wall picture and lights"),
            entries: &[
                entry_of_binding(
                    0,
                    wgpu::ShaderStages::COMPUTE,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry_of_binding(1, wgpu::ShaderStages::COMPUTE, FILTERING_SAMPLER),
                entry_of_binding(
                    2,
                    wgpu::ShaderStages::COMPUTE,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
    let shadow_distance_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("many_lights_demo shadow distances"),
            entries: &[entry_of_binding(
                0,
                wgpu::ShaderStages::COMPUTE,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )],
        });

    const UNIFORM_SLOT_KINDS: [UniformSlotKind; 8] = [
        UniformSlotKind::LightGlowsVertex,
        UniformSlotKind::LightGlowsFragment,
        UniformSlotKind::LightTorchesVertex,
        UniformSlotKind::LightTorchesFragment,
        UniformSlotKind::CompositeFragment,
        UniformSlotKind::OverlayVertex,
        UniformSlotKind::ShadowGlows,
        UniformSlotKind::ShadowTorches,
    ];
    let uniform_slots = UNIFORM_SLOT_KINDS
        .into_iter()
        .map(|kind| {
            const UNIFORM_BLOCK_SIZE_MAX: u64 = 64;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("many_lights_demo uniform block"),
                size: UNIFORM_BLOCK_SIZE_MAX,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = create_buffer_bind_group(
                gpu_device,
                &uniform_bind_group_layout,
                &buffer,
                "many_lights_demo uniform block",
            );
            UniformSlot {
                kind,
                buffer,
                bind_group,
            }
        })
        .collect();

    let bindings = BindingsOfRenderer {
        frame_and_light_bind_group_layout,
        distance_bind_group_layout,
        shadow_bind_group_layout,
        shadow_distance_bind_group_layout,
        uniform_slots,
        atlas_bind_group: None,
    };

    (
        bindings,
        uniform_bind_group_layout,
        texture_bind_group_layout,
    )
}

#[cfg(test)]
#[path = "rendering_tests.rs"]
mod tests;
