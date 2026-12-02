//! Sets up the graphics of asteroid syndicate and draws the sprites, the text and the analog tv
//! look.

use std::sync::Arc;

use fenrir_utils::asset_management::{
    AtlasArray, Pack, SHADER_BINARY_EXTENSION, create_atlas_array, load_code_shader,
    load_surface_from_pack,
};
use fenrir_utils::graphics::{
    ATLAS_FORMAT, BLIT_FILTER, FONT_GLYPH_FIRST, FONT_GLYPH_LAST, FRAME_FORMAT, GPU_BACKENDS, Gpu,
    QUAD_INDEX_COUNT, QUAD_VERTEX_BUFFER_SLOT, QuadGeometry, SAMPLER_ADDRESS_MODE, SAMPLER_FILTER,
    SAMPLER_MIPMAP_MODE, SPRITE_INSTANCE_BUFFER_SLOT, SpriteInstance, SpriteVertexInputs,
    WINDOW_IS_RESIZABLE, bind_quad_and_instances, create_color_target_texture,
    create_quad_geometry, create_sprite_instance_from_page, create_sprite_vertex_layout,
};
use fenrir_utils::math::{
    METER, calculate_screen_rect_in_world, convert_irect_to_frect, get_camera_matrix_2d,
    get_world_to_screen_2d,
};
use fenrir_utils::physics::check_collision_frecs;
use fenrir_utils::types::{Camera2D, FColor, FRect, IRect};
use glam::{IVec2, Mat4, Vec2};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::error::OsError;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::atlas_sprites_generated::ATLAS_FILE;
use crate::core_game_settings::SETTINGS_AT_START;
use crate::core_graphics::{
    AnalogPass, BindingsOfRenderer, FontPage, FrameTargets, Glyph, GpuOfGame, RenderConfiguration,
    Renderer, SpritePipeline, SurfaceOfWindow, UniformSlot, UniformSlotKind, create_font_page,
    read_gpu_of_game,
};
use crate::core_input::{WindowEvents, pump_events_of_window};
use crate::{GAME_TITLE, GAME_VERSION};

/// How many pixels of the projection one meter of the world takes.
pub(crate) const PIXELS_PER_METER: i32 = 100;

/// Where the game draws: into a window it opens, or without a window on the GPU the tests share.
#[derive(Debug)]
pub(crate) enum GraphicsKind<'a, 'gpu> {
    /// A window the event loop opens, with a GPU of its own.
    Window {
        /// The event loop of the window.
        event_loop: &'a mut EventLoop<()>,
        /// The events of the window, which also open it.
        window_events: &'a mut WindowEvents,
    },
    /// No window, on a GPU the game borrows.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the tests draw without a window, on the GPU they share"
        )
    )]
    Headless(&'gpu Gpu),
}

/// Returns whether the frame textures are there, which they are when they have a size.
#[must_use]
pub(crate) const fn are_frame_textures_present(frame_size: IVec2) -> bool {
    frame_size.x > 0 && frame_size.y > 0
}

/// Starts the commands of a frame. Every frame ends in the final frame texture; with a window,
/// the texture of the window is acquired to copy the final frame onto at the end of the frame.
///
/// Returns `None` when the frame textures are missing, or the texture of the window cannot be
/// acquired or does not have the size of the frame.
#[must_use]
pub(crate) fn begin_frame(
    frame_size: IVec2,
    output_texture: Option<&wgpu::Texture>,
    gpu_device: &Gpu,
    surface: Option<&SurfaceOfWindow>,
) -> Option<FrameTargets> {
    if !are_frame_textures_present(frame_size) {
        return None;
    }

    let output_target = output_texture?.create_view(&wgpu::TextureViewDescriptor::default());

    let swapchain_texture = match surface {
        Some(surface_of_the_window) => {
            let swapchain_texture = acquire_texture_of_surface(gpu_device, surface_of_the_window)?;
            let swapchain_size = swapchain_texture.texture.size();
            let swapchain_size = IVec2::new(
                i32::try_from(swapchain_size.width).unwrap_or(i32::MAX),
                i32::try_from(swapchain_size.height).unwrap_or(i32::MAX),
            );
            if swapchain_size != frame_size {
                return None;
            }

            Some(swapchain_texture)
        }
        None => None,
    };

    let command_buffer =
        gpu_device
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("asteroid_syndicate frame"),
            });

    Some(FrameTargets::new(
        command_buffer,
        swapchain_texture,
        output_target,
    ))
}

/// Starts a pass that clears a target, and pushes the uniform data of the vertex shader of a
/// sprite pipeline to its slot.
#[must_use]
pub(crate) fn begin_pass_on_target<'a>(
    command_buffer: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    frame_clear_color: FColor,
    pipeline: SpritePipeline,
    queue: &wgpu::Queue,
    uniform_slot: Option<&UniformSlot>,
) -> wgpu::RenderPass<'a> {
    let result = command_buffer.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("asteroid_syndicate pass on target"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(convert_fcolor_to_wgpu_color(frame_clear_color)),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });

    push_shaders_of_pipeline(
        queue,
        uniform_slot,
        bytemuck::bytes_of(&pipeline.vertex_shader),
    );

    result
}

/// The layer of the atlas in the texture array: the first layer, before the font page.
pub(crate) const ATLAS_INDEX: u32 = 0;

/// Returns where a rectangle of the world lies on the screen under a camera.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the places of the projection are whole pixels far below the size where f32 loses them"
)]
pub(crate) fn calculate_place_on_screen(frect_world: FRect, camera: Camera2D) -> FRect {
    let top_left = get_world_to_screen_2d(
        IVec2::new(frect_world.x as i32, frect_world.y as i32),
        camera,
    );
    let bottom_right = get_world_to_screen_2d(
        IVec2::new(
            (frect_world.x + frect_world.w) as i32,
            (frect_world.y + frect_world.h) as i32,
        ),
        camera,
    );

    FRect::new(
        top_left.x as f32,
        top_left.y as f32,
        (bottom_right.x - top_left.x) as f32,
        (bottom_right.y - top_left.y) as f32,
    )
}

/// Returns the rectangle of the world the camera shows on the screen.
#[must_use]
pub(crate) fn calculate_screen_rect(camera: Camera2D, projection_size: IVec2) -> FRect {
    let screen_rect_in_the_world = calculate_screen_rect_in_world(camera, projection_size)
        .unwrap_or_else(|| IRect::new(0, 0, 0, 0));

    convert_irect_to_frect(screen_rect_in_the_world, 1)
}

/// Returns the size of a line of text: the advances of its glyphs and the line height.
#[must_use]
pub(crate) fn calculate_size_of_text(glyphs: &[Glyph], line_height: f32, text: &str) -> Vec2 {
    let width: f32 = text
        .bytes()
        .filter_map(|character| read_glyph_of_byte(glyphs, character))
        .map(|glyph| glyph.advance)
        .sum();

    Vec2::new(width, line_height)
}

/// Returns the matrix from the world to the screen under a camera.
#[must_use]
pub(crate) fn calculate_view_projection(camera: Camera2D, projection: Mat4) -> Mat4 {
    projection * get_camera_matrix_2d(camera)
}

/// Empties the lists of the sprites and the glyphs of a frame.
pub(crate) fn clear_lists_of_renderer(
    world_sprites: &mut Vec<SpriteInstance>,
    ui_glyphs: &mut Vec<SpriteInstance>,
) {
    world_sprites.clear();
    ui_glyphs.clear();
}

/// Creates the GPU pipeline of the analog tv look: one triangle over the whole target, whose
/// fragment shader reads the frame texture. The bind group layouts are those of group 0, the
/// uniform block, and group 1, the texture array.
///
/// Returns `None` when a shader is not in the pack or the GPU refused the pipeline.
#[must_use]
pub(crate) fn create_analog_pipeline(
    gpu_device: &Gpu,
    color_target_format: wgpu::TextureFormat,
    asset_pack: &Pack,
    bind_group_layouts: &[Option<&wgpu::BindGroupLayout>],
) -> Option<wgpu::RenderPipeline> {
    let vertex_shader = create_shader_from_file(gpu_device, "analog_vertex", asset_pack)?;
    let fragment_shader = create_shader_from_file(gpu_device, "analog_fragment", asset_pack)?;

    const PIPELINE_NAME: &str = "asteroid_syndicate pipeline analog";
    let pipeline_layout =
        gpu_device
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(PIPELINE_NAME),
                bind_group_layouts,
                immediate_size: 0,
            });

    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let result = gpu_device
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(PIPELINE_NAME),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vertex_shader,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fragment_shader,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_target_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!(
            "asteroid_syndicate | the GPU graphics pipeline {PIPELINE_NAME} could not be created: {error}"
        );
        return None;
    }

    Some(result)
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
                "asteroid_syndicate | the GPU device could not claim the window: {surface_error}"
            );
            return None;
        }
    };

    let Some((result, adapter)) = Gpu::new_on_instance(&instance, Some(&surface), GAME_TITLE)
    else {
        tracing::error!("asteroid_syndicate | the GPU device could not be created");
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
            "asteroid_syndicate | the {} driver takes no surface format of the window",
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

/// Creates the GPU pipeline that draws sprites on the unit quad with a vertex and a fragment
/// shader of the pack, blended over what is drawn. The bind group layouts are those of group 0,
/// the uniform block, and group 1, the texture array.
///
/// Returns `None` when a shader is not in the pack or the GPU refused the pipeline.
#[must_use]
pub(crate) fn create_quad_pipeline(
    gpu_device: &Gpu,
    name: &str,
    vertex_shader_file: &str,
    fragment_shader_file: &str,
    color_target_format: wgpu::TextureFormat,
    asset_pack: &Pack,
    bind_group_layouts: &[Option<&wgpu::BindGroupLayout>],
) -> Option<wgpu::RenderPipeline> {
    let vertex_shader = create_shader_from_file(gpu_device, vertex_shader_file, asset_pack)?;
    let fragment_shader = create_shader_from_file(gpu_device, fragment_shader_file, asset_pack)?;

    let pipeline_layout =
        gpu_device
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts,
                immediate_size: 0,
            });

    const SPRITE_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 3, 4, 6]);
    let sprite_vertex_layout = create_sprite_vertex_layout(SPRITE_VERTEX_INPUTS);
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

    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);

    const ALPHA_BLEND_COMPONENT: wgpu::BlendComponent = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    const ALPHA_BLEND_STATE: wgpu::BlendState = wgpu::BlendState {
        color: ALPHA_BLEND_COMPONENT,
        alpha: ALPHA_BLEND_COMPONENT,
    };
    let result = gpu_device
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vertex_shader,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &vertex_buffers,
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fragment_shader,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_target_format,
                    blend: Some(ALPHA_BLEND_STATE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!(
            "asteroid_syndicate | the GPU graphics pipeline {name} could not be created: {error}"
        );
        return None;
    }

    Some(result)
}

/// Creates the sampler of the atlases and the frame texture.
#[must_use]
pub(crate) fn create_sampler(gpu_device: &Gpu) -> wgpu::Sampler {
    gpu_device.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("asteroid_syndicate sampler"),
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
    const SHADER_DIRECTORY: &str = "shaders/";
    let path = format!("{SHADER_DIRECTORY}{file}{SHADER_BINARY_EXTENSION}");
    let bytes_shader = load_code_shader(&path, asset_pack)?;
    if bytes_shader.is_empty() {
        tracing::error!("asteroid_syndicate | the shader {path} has no code");
        return None;
    }

    let Ok(shader_code) = String::from_utf8(bytes_shader) else {
        tracing::error!("asteroid_syndicate | the shader {path} is not UTF-8 text");
        return None;
    };

    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let result = gpu_device
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(file),
            source: wgpu::ShaderSource::Wgsl(shader_code.into()),
        });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!("asteroid_syndicate | the GPU shader {file} could not be created: {error}");
        return None;
    }

    Some(result)
}

/// Opens the window of the game in front of the other windows: the event loop opens it while
/// its events are pumped. The events of the window that come while it opens go to the window
/// events.
///
/// Returns `None` when the window could not be created.
#[must_use]
pub(crate) fn create_window(
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    title: &str,
    window_size: IVec2,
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
            "asteroid_syndicate | the window could not be created: the size {window_size} is negative"
        );
        return None;
    };

    let mut window_opener = WindowOpener {
        attributes_of_the_window: Some(
            Window::default_attributes()
                .with_title(title)
                .with_inner_size(PhysicalSize::new(width, height))
                .with_resizable(WINDOW_IS_RESIZABLE),
        ),
        window: None,
        window_events,
    };
    while window_opener.window.is_none() {
        if !pump_events_of_window(event_loop, &mut window_opener) {
            tracing::error!("asteroid_syndicate | the window could not be created: winit stopped");
            return None;
        }
    }

    let result = match window_opener.window {
        Some(Ok(window)) => window,
        Some(Err(window_error)) => {
            tracing::error!("asteroid_syndicate | the window could not be created: {window_error}");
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

/// Returns the render configuration of asteroid syndicate before its window and its GPU exist:
/// the projection of the field and the color the frame is cleared with.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn describe_render_configuration<'gpu>() -> RenderConfiguration<'gpu> {
    let projection_size = IVec2::new(
        SETTINGS_AT_START.field_width * PIXELS_PER_METER / METER,
        SETTINGS_AT_START.field_height * PIXELS_PER_METER / METER,
    );

    let mut result = RenderConfiguration::new(
        projection_size,
        FColor::new(0.05, 0.05, 0.08, 1.0),
        None,
        None,
        FontPage::default(),
        Mat4::IDENTITY,
    );

    result.projection = glam::camera::rh::proj::opengl::orthographic(
        0.0,
        projection_size.x as f32,
        projection_size.y as f32,
        0.0,
        -1.0,
        1.0,
    );

    result
}

/// Draws the frame texture with the analog tv look over the whole final frame texture.
pub(crate) fn draw_analog_pass(
    frame_targets: &mut FrameTargets,
    analog: &AnalogPass,
    frame_target: Option<&wgpu::Texture>,
    sampler: Option<&wgpu::Sampler>,
    gpu_device: &Gpu,
    bindings: Option<&BindingsOfRenderer>,
) {
    let (Some(bindings), Some(frame_target), Some(sampler), Some(analog_pipeline)) = (
        bindings,
        frame_target,
        sampler,
        analog.render_pipeline.as_ref(),
    ) else {
        return;
    };
    let Some(uniform_slot) = read_uniform_slot(bindings, UniformSlotKind::Analog) else {
        return;
    };

    let binding = create_texture_bind_group(
        gpu_device,
        &bindings.texture_bind_group_layout,
        frame_target,
        sampler,
        "asteroid_syndicate frame target",
    );

    let mut analog_pass =
        frame_targets
            .command_buffer
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("asteroid_syndicate analog"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame_targets.output_texture,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

    push_shaders_of_pipeline(
        &gpu_device.queue,
        Some(uniform_slot),
        bytemuck::bytes_of(&analog.pipeline.fragment_shader),
    );

    analog_pass.set_pipeline(analog_pipeline);
    analog_pass.set_bind_group(0, &uniform_slot.bind_group, &[]);
    analog_pass.set_bind_group(1, &binding, &[]);

    const FULL_SCREEN_TRIANGLE_VERTEX_COUNT: u32 = 3;
    analog_pass.draw(0..FULL_SCREEN_TRIANGLE_VERTEX_COUNT, 0..1);
}

/// Adds a sprite frame at a position to the sprites of the frame when it lies on the screen.
pub(crate) fn draw_atlas_sprite_when_visible(
    instances: &mut Vec<SpriteInstance>,
    source: FRect,
    position: Vec2,
    tint: FColor,
    screen_rect: FRect,
    layer_size: IVec2,
) {
    if !check_collision_frecs(
        FRect::new(position.x, position.y, source.w, source.h),
        screen_rect,
    ) {
        return;
    }

    draw_texture_rec(instances, ATLAS_INDEX, layer_size, source, position, tint);
}

/// Draws the instances of a list on the unit quad with a pipeline, the atlases and the uniform
/// block of a slot.
pub(crate) fn draw_quads_of_list(
    render_pass: &mut wgpu::RenderPass<'_>,
    atlas_binding: &wgpu::BindGroup,
    quad_geometry: Option<&QuadGeometry>,
    pipeline: Option<&wgpu::RenderPipeline>,
    uniform_slot: Option<&UniformSlot>,
    instance_buffer: Option<&wgpu::Buffer>,
    instance_count: usize,
) {
    let (Some(pipeline), Some(quad_geometry), Some(uniform_slot), Some(instance_buffer)) =
        (pipeline, quad_geometry, uniform_slot, instance_buffer)
    else {
        return;
    };
    let (Ok(index_count), Ok(instance_count)) = (
        u32::try_from(QUAD_INDEX_COUNT),
        u32::try_from(instance_count),
    ) else {
        return;
    };

    render_pass.set_pipeline(pipeline);
    render_pass.set_bind_group(0, &uniform_slot.bind_group, &[]);
    render_pass.set_bind_group(1, atlas_binding, &[]);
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
    glyphs: &[Glyph],
) {
    let mut pen_x = position.x;
    for glyph in text
        .bytes()
        .filter_map(|character| read_glyph_of_byte(glyphs, character))
    {
        const ATLAS_INDEX_OF_THE_FONT: u32 = ATLAS_INDEX + 1;
        draw_texture_rec(
            instances,
            ATLAS_INDEX_OF_THE_FONT,
            layer_size,
            glyph.page,
            Vec2::new(pen_x + glyph.offset.x, position.y + glyph.offset.y),
            tint,
        );
        pen_x += glyph.advance;
    }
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
    if source.w <= 0.0 || source.h <= 0.0 {
        return;
    }

    let sprite_instance = create_sprite_instance_from_page(
        source,
        texture_size,
        FRect::new(position.x, position.y, source.w, source.h),
        0.0,
        tint,
        atlas_index,
    );

    instances.push(sprite_instance);
}

/// Copies the final frame onto the window when there is one, submits the commands of the frame
/// and presents it.
pub(crate) fn end_frame(
    mut frame_targets: FrameTargets,
    gpu_device: &Gpu,
    surface: Option<&SurfaceOfWindow>,
) {
    if let (Some(swapchain_texture), Some(surface_of_the_window)) =
        (&frame_targets.swapchain_texture, surface)
    {
        let swapchain_view = swapchain_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        surface_of_the_window.blitter.copy(
            &gpu_device.device,
            &mut frame_targets.command_buffer,
            &frame_targets.output_texture,
            &swapchain_view,
        );
    }

    let _submission = gpu_device
        .queue
        .submit([frame_targets.command_buffer.finish()]);
    if let Some(swapchain_texture) = frame_targets.swapchain_texture {
        gpu_device.queue.present(swapchain_texture);
    }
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

/// Writes the uniform block of a shader of a pipeline to the GPU buffer of its slot.
pub(crate) fn push_shaders_of_pipeline(
    queue: &wgpu::Queue,
    uniform_slot: Option<&UniformSlot>,
    bytes_shader: &[u8],
) {
    let Some(uniform_slot) = uniform_slot else {
        return;
    };

    queue.write_buffer(&uniform_slot.buffer, 0, bytes_shader);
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

/// Loads the atlas of the pack and creates the font page, and uploads both as the layers of one
/// texture array: the atlas first, the font page after it.
///
/// Returns whether the atlases are created.
#[must_use]
pub(crate) fn try_create_atlases(
    atlases: &mut Option<AtlasArray>,
    font_page: &mut FontPage,
    gpu_device: &Gpu,
    asset_pack: &Pack,
) -> bool {
    let Some(atlas_surface) = load_surface_of_image_from_pack(ATLAS_FILE, asset_pack) else {
        return false;
    };

    let mut surface_font_page = None;

    const FONT_PAGE_LEADING: f32 = 1.15;
    const FONT_PAGE_PADDING: i32 = 1;
    const FONT_PAGE_WIDTH: i32 = 512;
    const FONT_PATH: &str = "fonts/pixantiqua.ttf";
    const FONT_SIZE: f32 = 48.0;
    let Some(font_page_loaded) = create_font_page(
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

    *font_page = font_page_loaded;
    let mut surfaces_atlases = vec![atlas_surface];
    surfaces_atlases.extend(surface_font_page);

    let surfaces: Vec<image::DynamicImage> = surfaces_atlases
        .into_iter()
        .map(image::DynamicImage::ImageRgba8)
        .collect();
    let Some(atlas_array) = create_atlas_array(
        gpu_device,
        &surfaces,
        ATLAS_FORMAT,
        "asteroid_syndicate atlas array",
    ) else {
        return false;
    };

    *atlases = Some(atlas_array);

    true
}

/// Creates the pipelines of the world, the text and the analog tv look, which all draw in the
/// format of the frame textures, with the layout of the uniform block at group 0 and the texture
/// array of the bindings at group 1.
///
/// Returns whether every pipeline is created.
#[must_use]
pub(crate) fn try_create_pipelines(
    world_pipeline: &mut Option<wgpu::RenderPipeline>,
    ui_pipeline: &mut Option<wgpu::RenderPipeline>,
    analog_pipeline: &mut Option<wgpu::RenderPipeline>,
    gpu_device: &Gpu,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    bindings: &BindingsOfRenderer,
    asset_pack: &Pack,
) -> bool {
    let bind_group_layouts = [
        Some(uniform_bind_group_layout),
        Some(&bindings.texture_bind_group_layout),
    ];

    let Some(world_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "asteroid_syndicate pipeline world",
        "sprite_vertex",
        "sprite_fragment",
        FRAME_FORMAT,
        asset_pack,
        &bind_group_layouts,
    ) else {
        return false;
    };

    *world_pipeline = Some(world_pipeline_created);

    let Some(ui_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "asteroid_syndicate pipeline ui",
        "sprite_vertex",
        "sprite_fragment",
        FRAME_FORMAT,
        asset_pack,
        &bind_group_layouts,
    ) else {
        return false;
    };

    *ui_pipeline = Some(ui_pipeline_created);

    let Some(analog_pipeline_created) =
        create_analog_pipeline(gpu_device, FRAME_FORMAT, asset_pack, &bind_group_layouts)
    else {
        return false;
    };

    *analog_pipeline = Some(analog_pipeline_created);

    true
}

/// Makes the frame texture and the final frame texture a size.
///
/// Returns whether the textures have the size.
#[must_use]
pub(crate) fn try_fit_frame_textures_to_size(
    frame_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    gpu_device: &Gpu,
    size: IVec2,
) -> bool {
    if size.x <= 0 || size.y <= 0 {
        tracing::error!(
            "asteroid_syndicate | the frame textures cannot be {} by {}, a size that is not above zero",
            size.x,
            size.y
        );
        return false;
    }

    let frame_textures_present = are_frame_textures_present(*frame_size);
    if frame_textures_present && *frame_size == size {
        return true;
    }

    let frame_textures_created = create_color_target_texture(
        gpu_device,
        FRAME_FORMAT,
        size,
        "asteroid_syndicate frame target",
    )
    .and_then(|frame_target_created| {
        create_color_target_texture(
            gpu_device,
            FRAME_FORMAT,
            size,
            "asteroid_syndicate output texture",
        )
        .map(|output_texture_created| (frame_target_created, output_texture_created))
    });
    let Some((frame_target_created, output_texture_created)) = frame_textures_created else {
        *frame_target = None;
        *output_texture = None;
        *frame_size = IVec2::ZERO;
        return false;
    };

    *frame_target = Some(frame_target_created);
    *output_texture = Some(output_texture_created);
    *frame_size = size;
    tracing::debug!(
        "asteroid_syndicate | the frame textures are rebuilt at {} by {}",
        size.x,
        size.y
    );

    true
}

/// Makes the frame textures the size of the window in pixels, or without a window the size of
/// the projection.
///
/// Returns whether the textures have the size.
#[must_use]
pub(crate) fn try_fit_frame_textures_to_window(
    frame_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    gpu_device: &Gpu,
    window: Option<&Window>,
    projection_size: IVec2,
) -> bool {
    let window_pixel_size = window.map_or(projection_size, |window| {
        let size = window.inner_size();
        IVec2::new(
            i32::try_from(size.width).unwrap_or(0),
            i32::try_from(size.height).unwrap_or(0),
        )
    });

    try_fit_frame_textures_to_size(
        frame_target,
        output_texture,
        frame_size,
        gpu_device,
        window_pixel_size,
    )
}

/// Opens the window and its GPU device, or takes the GPU of the tests, and creates the pipelines,
/// the atlases, the sampler, the quad and the frame textures.
///
/// Returns whether the graphics are set up.
#[must_use]
pub(crate) fn try_set_up_graphics<'gpu>(
    render_configuration: &mut RenderConfiguration<'gpu>,
    renderer: &mut Renderer,
    asset_pack: &Pack,
    graphics_kind: GraphicsKind<'_, 'gpu>,
) -> bool {
    let graphics_set_up =
        try_set_up_graphics_parts(render_configuration, renderer, asset_pack, graphics_kind);
    if !graphics_set_up {
        return false;
    }

    tracing::debug!("asteroid_syndicate | the window and the graphics are set up");

    true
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

/// Returns the wgpu color of a color.
#[must_use]
const fn convert_fcolor_to_wgpu_color(color: FColor) -> wgpu::Color {
    wgpu::Color {
        r: color.r as f64,
        g: color.g as f64,
        b: color.b as f64,
        a: color.a as f64,
    }
}

/// Creates the layouts of the uniform block and the texture array, and one uniform buffer and
/// bind group for each uniform slot: world, UI and analog.
///
/// Returns the bindings of the renderer, without the bind group of the atlases, and the layout
/// of the uniform block.
#[must_use]
fn create_bindings_of_renderer(gpu_device: &Gpu) -> (BindingsOfRenderer, wgpu::BindGroupLayout) {
    let device = &gpu_device.device;
    let uniform_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("asteroid_syndicate uniform block"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
    let texture_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("asteroid_syndicate texture array"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

    const UNIFORM_SLOT_KINDS: [UniformSlotKind; 3] = [
        UniformSlotKind::World,
        UniformSlotKind::Ui,
        UniformSlotKind::Analog,
    ];
    let uniform_slots = UNIFORM_SLOT_KINDS
        .into_iter()
        .map(|kind| {
            const UNIFORM_BLOCK_SIZE_MAX: u64 = 64;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("asteroid_syndicate uniform block"),
                size: UNIFORM_BLOCK_SIZE_MAX,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("asteroid_syndicate uniform block"),
                layout: &uniform_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            UniformSlot {
                kind,
                buffer,
                bind_group,
            }
        })
        .collect();

    let bindings = BindingsOfRenderer {
        texture_bind_group_layout,
        uniform_slots,
        atlas_bind_group: None,
    };

    (bindings, uniform_bind_group_layout)
}

/// Sets up the window and its GPU device, or takes the shared GPU device when headless, then
/// the pipelines, the atlases, the sampler, the quad geometry and the frame textures.
///
/// Returns `false` when one of these steps fails.
#[must_use]
fn try_set_up_graphics_parts<'gpu>(
    render_configuration: &mut RenderConfiguration<'gpu>,
    renderer: &mut Renderer,
    asset_pack: &Pack,
    graphics_kind: GraphicsKind<'_, 'gpu>,
) -> bool {
    match graphics_kind {
        GraphicsKind::Window {
            event_loop,
            window_events,
        } => {
            let title = format!("{GAME_TITLE} {GAME_VERSION}");
            let Some(window) = create_window(
                event_loop,
                window_events,
                &title,
                render_configuration.projection_size,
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

    let (bindings, uniform_bind_group_layout) = create_bindings_of_renderer(gpu_device);
    if !try_create_pipelines(
        &mut renderer.world.render_pipeline,
        &mut renderer.ui.render_pipeline,
        &mut renderer.analog.render_pipeline,
        gpu_device,
        &uniform_bind_group_layout,
        &bindings,
        asset_pack,
    ) {
        return false;
    }
    renderer.bindings = Some(bindings);

    if !try_create_atlases(
        &mut renderer.atlases,
        &mut render_configuration.font_page,
        gpu_device,
        asset_pack,
    ) {
        return false;
    }

    let sampler = create_sampler(gpu_device);
    if let (Some(bindings), Some(atlases)) = (&mut renderer.bindings, &renderer.atlases) {
        bindings.atlas_bind_group = Some(create_texture_bind_group(
            gpu_device,
            &bindings.texture_bind_group_layout,
            &atlases.texture,
            &sampler,
            "asteroid_syndicate atlas array",
        ));
    }
    renderer.sampler = Some(sampler);

    let Some(quad_geometry) = create_quad_geometry(gpu_device, "asteroid_syndicate quad") else {
        return false;
    };

    renderer.quad_geometry = Some(quad_geometry);

    try_fit_frame_textures_to_window(
        &mut renderer.world.target,
        &mut renderer.output_texture,
        &mut renderer.frame_size,
        gpu_device,
        render_configuration.window.as_deref(),
        render_configuration.projection_size,
    )
}
