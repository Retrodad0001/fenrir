//! Sets up the graphics of pong and draws the sprites, the text and the old tv look.

use std::sync::Arc;

use fenrir_utils::asset_management::{
    AtlasArray, Pack, SHADER_BINARY_EXTENSION, create_atlas_array, load_code_shader,
};
use fenrir_utils::graphics::{
    ATLAS_FORMAT, BLIT_FILTER, FONT_GLYPH_FIRST, FONT_GLYPH_LAST, FRAME_FORMAT, GPU_BACKENDS, Gpu,
    NO_TINT_COLOR, QUAD_INDEX_COUNT, QUAD_VERTEX_BUFFER_SLOT, QuadGeometry, SAMPLER_ADDRESS_MODE,
    SAMPLER_FILTER, SAMPLER_MIPMAP_MODE, SPRITE_INSTANCE_BUFFER_SLOT, SpriteInstance,
    SpriteVertexInputs, WINDOW_IS_RESIZABLE, bind_quad_and_instances, create_color_target_texture,
    create_quad_geometry, create_sprite_instance_from_page, create_sprite_vertex_layout,
};
use fenrir_utils::math::{
    METER, calculate_distance_per_tick, calculate_screen_rect_in_world, convert_irect_to_frect,
    get_camera_matrix_2d, get_world_to_screen_2d,
};
use fenrir_utils::physics::check_collision_frecs;
use fenrir_utils::types::{Camera2D, FColor, FRect, IRect};
use glam::{IVec2, Mat4, Vec2, Vec4};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::error::OsError;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Icon, Window, WindowAttributes, WindowId};

use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::{ATLAS_FILE, frame_of_sprite};
use crate::core_asset_management::load_surface_of_image_from_pack;
use crate::core_debug::{DebugInfo, draw_debug_interface_pass};
use crate::core_game_settings::SETTINGS_AT_START;
use crate::core_graphics::{
    BindingsOfRenderer, FontPage, FrameTargets, Glyph, GpuOfGame, PostPass, RenderConfiguration,
    Renderer, SpritesPipeline, SurfaceOfWindow, UniformSlot, UniformSlotKind, create_font_page,
    read_gpu_of_game,
};
use crate::core_input::{WindowEvents, pump_events_of_window};
use crate::scene_game::SceneGameMenuChoiceKind;
use crate::scene_startup::SceneStartupMenuChoiceKind;
use crate::{
    GAME_TITLE, GAME_VERSION, MENU_CHOICE_KINDS, MenuChoiceKind, calculate_index_of_menu_choice,
    read_menu_choice,
};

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

/// Returns whether the frame texture and the final frame texture are there.
#[must_use]
pub(crate) const fn are_frame_textures_present(
    world_target: Option<&wgpu::Texture>,
    output_texture: Option<&wgpu::Texture>,
) -> bool {
    world_target.is_some() && output_texture.is_some()
}

/// Starts the commands of a frame. Every pass draws into the final frame texture; with a window,
/// the texture of the window is acquired to copy the final frame onto at the end of the frame.
///
/// Returns `None` when the frame textures are missing, or the texture of the window cannot be
/// acquired or does not have the size of the frame.
#[must_use]
pub(crate) fn begin_frame(
    gpu_device: &Gpu,
    surface: Option<&SurfaceOfWindow>,
    world_target: Option<&wgpu::Texture>,
    output_texture: Option<&wgpu::Texture>,
    frame_size: IVec2,
) -> Option<FrameTargets> {
    if !are_frame_textures_present(world_target, output_texture) {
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
                label: Some("pong frame"),
            });

    Some(FrameTargets::new(
        command_buffer,
        swapchain_texture,
        output_target,
    ))
}

/// Starts the pass of the world, which clears the frame texture.
#[must_use]
pub(crate) fn begin_world_pass<'a>(
    command_buffer: &'a mut wgpu::CommandEncoder,
    world_target: &wgpu::Texture,
    frame_clear_color: FColor,
) -> wgpu::RenderPass<'a> {
    let world_target_view = world_target.create_view(&wgpu::TextureViewDescriptor::default());

    command_buffer.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("pong world"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &world_target_view,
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
    })
}

/// The layer of the atlas in the texture array: the first layer, before the font page.
pub(crate) const ATLAS_INDEX: u32 = 0;
/// The layer of the font page in the texture array: the layer after the atlas.
pub(crate) const FONT_PAGE_INDEX: u32 = ATLAS_INDEX + 1;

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

    FRect {
        x: top_left.x as f32,
        y: top_left.y as f32,
        w: (bottom_right.x - top_left.x) as f32,
        h: (bottom_right.y - top_left.y) as f32,
    }
}

/// Returns where the menu items lie: centered below the title, one spacing apart.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin procedure multiplies and adds in two roundings, not in one fused step"
)]
pub(crate) fn calculate_places_of_menu_choices(
    menu_texts: &[&'static str; 2],
    glyphs: &[Glyph],
    line_height: f32,
    projection_size: IVec2,
    menu_title_y: f32,
    menu_item_spacing: f32,
) -> [FRect; 2] {
    let first_item_y = menu_title_y + 2.0 * menu_item_spacing;

    MENU_CHOICE_KINDS.map(|menu_choice_kind| {
        let size_text = calculate_size_of_text(
            glyphs,
            line_height,
            read_menu_choice(menu_texts, menu_choice_kind),
        );
        FRect {
            x: (projection_size.x as f32 - size_text.x) / 2.0,
            y: first_item_y
                + calculate_index_of_menu_choice(menu_choice_kind) as f32 * menu_item_spacing,
            w: size_text.x,
            h: size_text.y,
        }
    })
}

/// Returns how far the collapse of a frame is drawn between the ticks, between 0 and 1.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the ticks of a collapse are a few dozen"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin procedure multiplies and adds in two roundings, not in one fused step"
)]
pub(crate) fn calculate_progress_of_collapse(
    collapse_ticks: i32,
    collapse_ticks_previous: i32,
    previous_tick_valid: bool,
    collapse_ticks_total: i32,
    alpha: f32,
) -> f32 {
    let collapse_ticks_drawn = if previous_tick_valid && collapse_ticks >= collapse_ticks_previous {
        collapse_ticks_previous as f32 + (collapse_ticks - collapse_ticks_previous) as f32 * alpha
    } else {
        collapse_ticks as f32
    };

    collapse_ticks_drawn / collapse_ticks_total as f32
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

/// Empties the lists of the sprites of a frame and the uniform data of the sprites pipeline.
pub(crate) fn clear_lists_of_renderer(
    sprites: &mut Vec<SpriteInstance>,
    sprites_bloomed: &mut Vec<SpriteInstance>,
    waves: &mut Vec<SpriteInstance>,
    sprites_pipeline: &mut SpritesPipeline,
    glyphs: &mut Vec<SpriteInstance>,
    frames: &mut Vec<SpriteInstance>,
) {
    sprites.clear();
    sprites_bloomed.clear();
    waves.clear();
    *sprites_pipeline = SpritesPipeline::default();
    glyphs.clear();
    frames.clear();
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
            tracing::error!("pong | the GPU device could not claim the window: {surface_error}");
            return None;
        }
    };

    let Some((result, adapter)) = Gpu::new_on_instance(&instance, Some(&surface), GAME_TITLE)
    else {
        tracing::error!("pong | the GPU device could not be created");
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
    let alpha_mode = if capabilities
        .alpha_modes
        .contains(&wgpu::CompositeAlphaMode::Opaque)
    {
        Some(wgpu::CompositeAlphaMode::Opaque)
    } else {
        capabilities.alpha_modes.first().copied()
    };
    let (Some(format), Some(alpha_mode)) = (format, alpha_mode) else {
        tracing::error!(
            "pong | the {} driver takes no surface format of the window",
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
/// shader of the pack, blended over what is drawn.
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
    vertex_inputs: SpriteVertexInputs,
    color_target_format: wgpu::TextureFormat,
    asset_pack: &Pack,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    bindings: &BindingsOfRenderer,
) -> Option<wgpu::RenderPipeline> {
    let vertex_shader = create_shader_from_file(gpu_device, vertex_shader_file, asset_pack)?;
    let fragment_shader = create_shader_from_file(gpu_device, fragment_shader_file, asset_pack)?;

    let pipeline_layout =
        gpu_device
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[
                    Some(uniform_bind_group_layout),
                    Some(&bindings.texture_bind_group_layout),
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
        tracing::error!("pong | the GPU graphics pipeline {name} could not be created: {error}");
        return None;
    }

    Some(result)
}

/// Creates the sampler of the atlases and the frame texture.
#[must_use]
pub(crate) fn create_sampler(gpu_device: &Gpu) -> wgpu::Sampler {
    gpu_device.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("pong sampler"),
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
        tracing::error!("pong | the shader {path} has no code");
        return None;
    }

    let Ok(shader_code) = String::from_utf8(bytes_shader) else {
        tracing::error!("pong | the shader {path} is not UTF-8 text");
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
        tracing::error!("pong | the GPU shader {file} could not be created: {error}");
        return None;
    }

    Some(result)
}

/// Opens the window of the game in front of the other windows: the event loop opens it while
/// its events are pumped.
///
/// Returns `None` when the window could not be created.
#[must_use]
pub(crate) fn create_window(
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    title: &str,
    window_size: IVec2,
) -> Option<Arc<Window>> {
    /// Creates the window when winit resumes, and keeps the events of the window winit hands
    /// over while it opens, which the first frame reads.
    #[derive(Debug)]
    struct OpeningOfWindow {
        attributes_of_the_window: Option<WindowAttributes>,
        window: Option<Result<Arc<Window>, OsError>>,
        events: Vec<WindowEvent>,
    }

    impl ApplicationHandler for OpeningOfWindow {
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
            self.events.push(event);
        }
    }

    let (Ok(width), Ok(height)) = (u32::try_from(window_size.x), u32::try_from(window_size.y))
    else {
        tracing::error!(
            "pong | the window could not be created: the size {window_size} is negative"
        );
        return None;
    };

    let mut opening_of_the_window = OpeningOfWindow {
        attributes_of_the_window: Some(
            Window::default_attributes()
                .with_title(title)
                .with_inner_size(PhysicalSize::new(width, height))
                .with_resizable(WINDOW_IS_RESIZABLE),
        ),
        window: None,
        events: Vec::new(),
    };
    while opening_of_the_window.window.is_none() {
        if !pump_events_of_window(event_loop, &mut opening_of_the_window) {
            tracing::error!("pong | the window could not be created: winit stopped");
            return None;
        }
    }

    window_events
        .events
        .append(&mut opening_of_the_window.events);

    let result = match opening_of_the_window.window {
        Some(Ok(window)) => window,
        Some(Err(window_error)) => {
            tracing::error!("pong | the window could not be created: {window_error}");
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

/// Returns the render configuration of pong before its window and its GPU exist: the projection
/// of the field and the layout of the menus.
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
        ["start game", "quit game"],
        260.0,
        90.0,
        None,
        None,
        FontPage::default(),
        Mat4::IDENTITY,
    );

    result.projection = create_matrix_ortho3d(
        0.0,
        projection_size.x as f32,
        projection_size.y as f32,
        0.0,
        -1.0,
        1.0,
    );

    result
}

/// Returns the orthographic projection the Odin `linalg.matrix_ortho3d_f32` returns with its
/// z axis flipped: every factor is divided by its span instead of multiplied by its inverse, so
/// the translations come out exactly.
#[must_use]
fn create_matrix_ortho3d(
    left: f32,
    right: f32,
    bottom: f32,
    top: f32,
    near: f32,
    far: f32,
) -> Mat4 {
    let column_z = Vec4::new(0.0, 0.0, 2.0 / (far - near), 0.0);

    Mat4::from_cols(
        Vec4::new(2.0 / (right - left), 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 / (top - bottom), 0.0, 0.0),
        -column_z,
        Vec4::new(
            -(right + left) / (right - left),
            -(top + bottom) / (top - bottom),
            -(far + near) / (far - near),
            1.0,
        ),
    )
}

/// Returns where a place of the world is drawn on the projection.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the world is far below the size where f32 loses its units"
)]
pub(crate) fn determine_draw_position_based_on_world_position(position_world: IVec2) -> Vec2 {
    let unit = (METER / PIXELS_PER_METER) as f32;

    Vec2::new(
        position_world.x as f32 / unit,
        position_world.y as f32 / unit,
    )
}

/// Returns where a place of the world is drawn between the last tick and this one, or at this
/// tick when the place jumped.
#[must_use]
pub(crate) fn determine_draw_position_between_ticks(
    position_world: IVec2,
    position_world_previous: IVec2,
    previous_tick_valid: bool,
    speed_max: i32,
    alpha: f32,
) -> Vec2 {
    let result = determine_draw_position_based_on_world_position(position_world);
    let movement = position_world - position_world_previous;

    const TICKS_OF_MOVE_MAX: i32 = 2;
    let move_max = TICKS_OF_MOVE_MAX * calculate_distance_per_tick(speed_max);
    if !previous_tick_valid || movement.x.abs() > move_max || movement.y.abs() > move_max {
        return result;
    }

    let position_previous =
        determine_draw_position_based_on_world_position(position_world_previous);

    position_previous + (result - position_previous) * alpha
}

/// Returns the menu choice of a menu choice of the game scene.
#[must_use]
pub(crate) const fn determine_menu_choice_based_on_scene_game_menu_choice(
    menu_choice: SceneGameMenuChoiceKind,
) -> MenuChoiceKind {
    match menu_choice {
        SceneGameMenuChoiceKind::StartGame => MenuChoiceKind::StartGame,
        SceneGameMenuChoiceKind::QuitGame => MenuChoiceKind::QuitGame,
    }
}

/// Returns the menu choice of a menu choice of the startup scene.
#[must_use]
pub(crate) const fn determine_menu_choice_based_on_scene_startup_menu_choice(
    menu_choice: SceneStartupMenuChoiceKind,
) -> MenuChoiceKind {
    match menu_choice {
        SceneStartupMenuChoiceKind::StartGame => MenuChoiceKind::StartGame,
        SceneStartupMenuChoiceKind::QuitGame => MenuChoiceKind::QuitGame,
    }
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
    let dest = FRect {
        x: position.x,
        y: position.y,
        w: source.w,
        h: source.h,
    };
    if !check_collision_frecs(dest, screen_rect) {
        return;
    }

    draw_texture_rec(instances, ATLAS_INDEX, layer_size, source, position, tint);
}

/// Adds a title centered on the projection at the height of the menu title.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn draw_centered_title(
    instances: &mut Vec<SpriteInstance>,
    title: &str,
    layer_size: IVec2,
    title_color: FColor,
    menu_title_y: f32,
    line_height: f32,
    projection_size: IVec2,
    glyphs_text: &[Glyph],
) {
    let size_title = calculate_size_of_text(glyphs_text, line_height, title);
    draw_text(
        instances,
        glyphs_text,
        title,
        Vec2::new(
            (projection_size.as_vec2().x - size_title.x) / 2.0,
            menu_title_y,
        ),
        title_color,
        layer_size,
    );
}

/// Adds the frame texture, which gets lower and then narrower while the frame collapses, to the
/// frames of the post pass.
pub(crate) fn draw_collapsing_frame(
    frames: &mut Vec<SpriteInstance>,
    progress_collapse: f32,
    frame_size: IVec2,
    width_collapse_start: f32,
    projection_size: IVec2,
) {
    let share_width = remap_clamped(progress_collapse, width_collapse_start, 1.0, 1.0, 0.0);
    let share_height = 1.0 - progress_collapse;
    let size_of_the_projection = projection_size.as_vec2();
    let size_frame = size_of_the_projection * Vec2::new(share_width, share_height);
    let corner_frame = (size_of_the_projection - size_frame) / 2.0;
    let dest_frame = FRect {
        x: corner_frame.x,
        y: corner_frame.y,
        w: size_frame.x,
        h: size_frame.y,
    };
    let size_of_the_frame = frame_size.as_vec2();
    draw_texture_dest(
        frames,
        0,
        frame_size,
        FRect::new(0.0, 0.0, size_of_the_frame.x, size_of_the_frame.y),
        dest_frame,
        NO_TINT_COLOR,
    );
}

/// Adds the menu items, the marked one in its own list and color.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn draw_menu_items(
    instances_unmarked: &mut Vec<SpriteInstance>,
    instances_marked: &mut Vec<SpriteInstance>,
    layer_size: IVec2,
    menu_choice: MenuChoiceKind,
    menu_texts: &[&'static str; 2],
    menu_marked_color: FColor,
    menu_unmarked_color: FColor,
    menu_title_y: f32,
    menu_item_spacing: f32,
    line_height: f32,
    projection_size: IVec2,
    glyphs_text: &[Glyph],
) {
    let places_menu_choices = calculate_places_of_menu_choices(
        menu_texts,
        glyphs_text,
        line_height,
        projection_size,
        menu_title_y,
        menu_item_spacing,
    );
    for menu_choice_kind in MENU_CHOICE_KINDS {
        let (instances, color) = if menu_choice_kind == menu_choice {
            (&mut *instances_marked, menu_marked_color)
        } else {
            (&mut *instances_unmarked, menu_unmarked_color)
        };

        let place = read_menu_choice(&places_menu_choices, menu_choice_kind);
        draw_text(
            instances,
            glyphs_text,
            read_menu_choice(menu_texts, menu_choice_kind),
            Vec2::new(place.x, place.y),
            color,
            layer_size,
        );
    }
}

/// Draws the frames of the post pass with the old tv look into the final frame texture, which it
/// clears first.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU and the bindings wgpu needs"
)]
pub(crate) fn draw_post_pass(
    frame_targets: &mut FrameTargets,
    post: &PostPass,
    quad_geometry: Option<&QuadGeometry>,
    world_target: Option<&wgpu::Texture>,
    sampler: Option<&wgpu::Sampler>,
    frames_uploaded: bool,
    gpu_device: &Gpu,
    bindings: Option<&BindingsOfRenderer>,
) {
    let mut post_pass =
        frame_targets
            .command_buffer
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pong post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame_targets.output_texture,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(convert_fcolor_to_wgpu_color(
                            post.output_clear_color,
                        )),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

    if !frames_uploaded || post.frames.is_empty() {
        return;
    }

    let (Some(bindings), Some(world_target), Some(sampler)) = (bindings, world_target, sampler)
    else {
        return;
    };
    let world_target_binding = create_texture_bind_group(
        gpu_device,
        &bindings.texture_bind_group_layout,
        world_target,
        sampler,
        "pong frame texture",
    );
    let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::Post);
    push_shaders_of_pipeline(
        &gpu_device.queue,
        uniform_slot,
        bytemuck::bytes_of(&post.pipeline.vertex_shader),
    );
    draw_quads_of_list(
        &mut post_pass,
        quad_geometry,
        post.render_pipeline.as_ref(),
        &world_target_binding,
        uniform_slot,
        post.frames_buffer.buffer.as_ref(),
        post.frames.len(),
    );
}

/// Draws the instances of a list on the unit quad with a pipeline, a texture and the uniform
/// block of a slot.
pub(crate) fn draw_quads_of_list(
    render_pass: &mut wgpu::RenderPass<'_>,
    quad_geometry: Option<&QuadGeometry>,
    pipeline: Option<&wgpu::RenderPipeline>,
    binding: &wgpu::BindGroup,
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
    render_pass.set_bind_group(1, binding, &[]);
    bind_quad_and_instances(render_pass, quad_geometry, instance_buffer);
    render_pass.draw_indexed(0..index_count, 0, 0..instance_count);
}

/// Adds the glyphs of a line of text from a position to a list.
pub(crate) fn draw_text(
    instances: &mut Vec<SpriteInstance>,
    glyphs: &[Glyph],
    text: &str,
    position: Vec2,
    tint: FColor,
    layer_size: IVec2,
) {
    let mut pen_x = position.x;
    for glyph in text
        .bytes()
        .filter_map(|character| read_glyph_of_byte(glyphs, character))
    {
        draw_texture_rec(
            instances,
            FONT_PAGE_INDEX,
            layer_size,
            glyph.page,
            Vec2::new(pen_x + glyph.offset.x, position.y + glyph.offset.y),
            tint,
        );
        pen_x += glyph.advance;
    }
}

/// Adds a rectangle of an atlas layer drawn over a destination to a list.
pub(crate) fn draw_texture_dest(
    instances: &mut Vec<SpriteInstance>,
    atlas_index: u32,
    texture_size: IVec2,
    source: FRect,
    dest: FRect,
    tint: FColor,
) {
    if dest.w <= 0.0 || dest.h <= 0.0 {
        return;
    }

    let sprite_instance =
        create_sprite_instance_from_page(source, texture_size, dest, 0.0, tint, atlas_index);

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
    if source.w <= 0.0 || source.h <= 0.0 {
        return;
    }

    let sprite_instance = create_sprite_instance_from_page(
        source,
        texture_size,
        FRect {
            x: position.x,
            y: position.y,
            w: source.w,
            h: source.h,
        },
        0.0,
        tint,
        atlas_index,
    );

    instances.push(sprite_instance);
}

/// Draws the glyphs over the world in the frame texture.
pub(crate) fn draw_ui_pass(
    command_buffer: &mut wgpu::CommandEncoder,
    renderer: &Renderer,
    glyphs_uploaded: bool,
    gpu_device: &Gpu,
) {
    if !glyphs_uploaded || renderer.ui.glyphs.is_empty() {
        return;
    }

    let (Some(world_target), Some(bindings)) = (&renderer.world.target, &renderer.bindings) else {
        return;
    };
    let Some(atlas_binding) = &bindings.atlas_bind_group else {
        return;
    };
    let world_target_view = world_target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut ui_pass = command_buffer.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("pong ui"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &world_target_view,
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
    });

    let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::Ui);
    push_shaders_of_pipeline(
        &gpu_device.queue,
        uniform_slot,
        bytemuck::bytes_of(&renderer.ui.pipeline.vertex_shader),
    );
    draw_quads_of_list(
        &mut ui_pass,
        renderer.quad_geometry.as_ref(),
        renderer.ui.render_pipeline.as_ref(),
        atlas_binding,
        uniform_slot,
        renderer.ui.glyphs_buffer.buffer.as_ref(),
        renderer.ui.glyphs.len(),
    );
}

/// Draws the debug interface into the final frame texture, copies the final frame onto the
/// window when there is one, submits the commands of the frame and presents it.
pub(crate) fn end_frame(
    mut frame_targets: FrameTargets,
    gpu_device: &Gpu,
    surface: Option<&SurfaceOfWindow>,
    debug_info: &mut DebugInfo,
) {
    let mut command_buffers = draw_debug_interface_pass(&mut frame_targets, gpu_device, debug_info);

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

    command_buffers.push(frame_targets.command_buffer.finish());
    let _submission = gpu_device.queue.submit(command_buffers);
    if let Some(swapchain_texture) = frame_targets.swapchain_texture {
        gpu_device.queue.present(swapchain_texture);
    }
}

/// Writes the uniform block of the vertex shader of a pipeline to the GPU buffer of its slot.
pub(crate) fn push_shaders_of_pipeline(
    queue: &wgpu::Queue,
    uniform_slot: Option<&UniformSlot>,
    bytes_vertex_shader: &[u8],
) {
    let Some(uniform_slot) = uniform_slot else {
        return;
    };

    queue.write_buffer(&uniform_slot.buffer, 0, bytes_vertex_shader);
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

/// Sets the icon of the window to a sprite frame of an atlas.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the frames of the sprites are whole pixels of their atlases"
)]
pub(crate) fn set_icon_of_window(
    window: &Window,
    atlas_surface: &image::RgbaImage,
    sprite_icon: FRect,
) {
    let icon_surface = image::imageops::crop_imm(
        atlas_surface,
        sprite_icon.x as i32 as u32,
        sprite_icon.y as i32 as u32,
        sprite_icon.w as i32 as u32,
        sprite_icon.h as i32 as u32,
    )
    .to_image();
    let (width, height) = icon_surface.dimensions();
    match Icon::from_rgba(icon_surface.into_raw(), width, height) {
        Ok(icon) => window.set_window_icon(Some(icon)),
        Err(icon_error) => {
            tracing::warn!(
                "pong | the surface of the window icon could not be created: {icon_error}"
            );
        }
    }
}

/// Loads the atlas of the pack and creates the font page, and uploads both as the layers of one
/// texture array. With a window, the icon of the window is set from its sprite frame.
///
/// Returns whether the atlases are created.
#[must_use]
pub(crate) fn try_create_atlases(
    atlases: &mut Option<AtlasArray>,
    font_page: &mut FontPage,
    window: Option<&Window>,
    gpu_device: &Gpu,
    asset_pack: &Pack,
) -> bool {
    let Some(atlas_surface) = load_surface_of_image_from_pack(ATLAS_FILE, asset_pack) else {
        return false;
    };

    let sprite_icon = frame_of_sprite(AtlasSpriteKind::Icon0);
    if let Some(window) = window {
        set_icon_of_window(window, &atlas_surface, sprite_icon);
    }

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

    let surfaces: Vec<image::DynamicImage> = [Some(atlas_surface), surface_font_page]
        .into_iter()
        .flatten()
        .map(image::DynamicImage::ImageRgba8)
        .collect();
    let Some(atlas_array) =
        create_atlas_array(gpu_device, &surfaces, ATLAS_FORMAT, "pong atlas array")
    else {
        return false;
    };

    *atlases = Some(atlas_array);

    true
}

/// Creates the pipelines of the world, the text and the old tv look, which all draw in the format
/// of the frame textures.
///
/// Returns whether every pipeline is created.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the bind group layouts wgpu needs"
)]
pub(crate) fn try_create_pipelines(
    sprites_pipeline: &mut Option<wgpu::RenderPipeline>,
    wave_pipeline: &mut Option<wgpu::RenderPipeline>,
    ui_pipeline: &mut Option<wgpu::RenderPipeline>,
    post_pipeline: &mut Option<wgpu::RenderPipeline>,
    gpu_device: &Gpu,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    bindings: &BindingsOfRenderer,
    asset_pack: &Pack,
) -> bool {
    const SPRITE_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 3, 4, 6]);
    let Some(sprites_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "pong pipeline sprites",
        "sprites_vertex",
        "bloom_fragment",
        SPRITE_VERTEX_INPUTS,
        FRAME_FORMAT,
        asset_pack,
        uniform_bind_group_layout,
        bindings,
    ) else {
        return false;
    };

    *sprites_pipeline = Some(sprites_pipeline_created);

    let Some(wave_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "pong pipeline wave",
        "wave_vertex",
        "sprite_fragment",
        SPRITE_VERTEX_INPUTS,
        FRAME_FORMAT,
        asset_pack,
        uniform_bind_group_layout,
        bindings,
    ) else {
        return false;
    };

    *wave_pipeline = Some(wave_pipeline_created);

    let Some(ui_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "pong pipeline ui",
        "sprite_vertex",
        "sprite_fragment",
        SPRITE_VERTEX_INPUTS,
        FRAME_FORMAT,
        asset_pack,
        uniform_bind_group_layout,
        bindings,
    ) else {
        return false;
    };

    *ui_pipeline = Some(ui_pipeline_created);

    const OLD_TV_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 3]);
    let Some(old_tv_pipeline_created) = create_quad_pipeline(
        gpu_device,
        "pong pipeline old tv",
        "old_tv_vertex",
        "old_tv_fragment",
        OLD_TV_VERTEX_INPUTS,
        FRAME_FORMAT,
        asset_pack,
        uniform_bind_group_layout,
        bindings,
    ) else {
        return false;
    };

    *post_pipeline = Some(old_tv_pipeline_created);

    true
}

/// Makes the frame texture and the final frame texture a size.
///
/// Returns whether the textures have the size.
#[must_use]
pub(crate) fn try_fit_frame_textures_to_size(
    world_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    gpu_device: &Gpu,
    size: IVec2,
) -> bool {
    if size.x <= 0 || size.y <= 0 {
        tracing::error!(
            "pong | the frame textures of {} by {} have no area",
            size.x,
            size.y
        );
        return false;
    }

    let frame_textures_present =
        are_frame_textures_present(world_target.as_ref(), output_texture.as_ref());
    if frame_textures_present && *frame_size == size {
        return true;
    }

    let frame_textures =
        create_color_target_texture(gpu_device, FRAME_FORMAT, size, "pong frame texture").and_then(
            |frame_texture| {
                create_color_target_texture(gpu_device, FRAME_FORMAT, size, "pong output texture")
                    .map(|output_texture_created| (frame_texture, output_texture_created))
            },
        );
    let Some((frame_texture, output_texture_created)) = frame_textures else {
        *world_target = None;
        *output_texture = None;
        *frame_size = IVec2::ZERO;
        return false;
    };

    *world_target = Some(frame_texture);
    *output_texture = Some(output_texture_created);
    *frame_size = size;
    tracing::debug!(
        "pong | the frame textures are rebuilt at {} by {}",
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
    world_target: &mut Option<wgpu::Texture>,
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
        world_target,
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

    tracing::debug!("pong | the window and the graphics are set up");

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

/// Returns the texture of the window surface to draw the frame to, or `None` when the window has
/// no size or the surface gives no texture. A surface that is outdated or lost is configured
/// again.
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

/// Returns a color of the game as a color of wgpu.
#[must_use]
const fn convert_fcolor_to_wgpu_color(color: FColor) -> wgpu::Color {
    wgpu::Color {
        r: color.r as f64,
        g: color.g as f64,
        b: color.b as f64,
        a: color.a as f64,
    }
}

/// Returns the bindings of the renderer: the layout of the texture array and its sampler, and a
/// uniform buffer with its bind group for each uniform slot. The atlas bind group is not created
/// yet.
#[must_use]
fn create_bindings_of_renderer(
    gpu_device: &Gpu,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
) -> BindingsOfRenderer {
    let device = &gpu_device.device;
    let texture_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pong texture array"),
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

    const UNIFORM_SLOT_KINDS: [UniformSlotKind; 5] = [
        UniformSlotKind::Sprites,
        UniformSlotKind::SpritesBloomed,
        UniformSlotKind::Waves,
        UniformSlotKind::Ui,
        UniformSlotKind::Post,
    ];
    let uniform_slots = UNIFORM_SLOT_KINDS
        .into_iter()
        .map(|kind| {
            const UNIFORM_BLOCK_SIZE_MAX: u64 = 80;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pong uniform block"),
                size: UNIFORM_BLOCK_SIZE_MAX,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("pong uniform block"),
                layout: uniform_bind_group_layout,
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

    BindingsOfRenderer {
        texture_bind_group_layout,
        uniform_slots,
        atlas_bind_group: None,
    }
}

/// Returns the layout of the bind group of a uniform block the vertex shader reads.
#[must_use]
fn create_uniform_bind_group_layout(gpu_device: &Gpu) -> wgpu::BindGroupLayout {
    gpu_device
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pong uniform block"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        })
}

/// Returns a value moved from the old range to the same place in the new range, clamped to the
/// new range. When the old range is empty, it returns the middle of the new range.
#[must_use]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin `math.remap` multiplies and adds in two roundings, not in one fused step"
)]
fn remap_clamped(value: f32, old_min: f32, old_max: f32, new_min: f32, new_max: f32) -> f32 {
    let old_range = old_max - old_min;
    let new_range = new_max - new_min;
    let remapped = if old_range == 0.0 {
        new_min + new_range / 2.0
    } else {
        ((value - old_min) / old_range) * new_range + new_min
    };

    remapped.max(new_min.min(new_max)).min(new_min.max(new_max))
}

/// Sets up the graphics: the window and its GPU device, or the shared GPU device when headless,
/// then the pipelines, the atlases, the sampler, the quad and the frame textures. Returns whether
/// every part was set up.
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

    let uniform_bind_group_layout = create_uniform_bind_group_layout(gpu_device);
    let bindings = create_bindings_of_renderer(gpu_device, &uniform_bind_group_layout);
    if !try_create_pipelines(
        &mut renderer.world.sprites_render_pipeline,
        &mut renderer.world.wave_render_pipeline,
        &mut renderer.ui.render_pipeline,
        &mut renderer.post.render_pipeline,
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
        render_configuration.window.as_deref(),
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
            "pong atlas array",
        ));
    }
    renderer.sampler = Some(sampler);

    let Some(quad_geometry) = create_quad_geometry(gpu_device, "pong quad") else {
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
