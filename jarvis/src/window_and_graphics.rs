//! Creates the window, the GPU and the resources jarvis draws its picture with.

use std::sync::Arc;

use fenrir_utils::asset_management::{SHADER_BINARY_EXTENSION, create_atlas_array};
use fenrir_utils::file_helpers::determine_path_asset;
use fenrir_utils::graphics::{
    ATLAS_FORMAT, GPU_BACKENDS, Gpu, QUAD_VERTEX_BUFFER_SLOT, SAMPLER_ADDRESS_MODE,
    SPRITE_INSTANCE_BUFFER_SLOT, SpriteVertexInputs, WINDOW_IS_RESIZABLE, create_instance_buffer,
    create_quad_geometry, create_sprite_vertex_layout,
};
use fenrir_utils::types::FColor;
use glam::IVec2;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::error::OsError;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::WINDOW_TITLE;
use crate::core_graphics::{PicturePass, RenderConfiguration, Renderer, WavePipeline};
use crate::core_input_frame::{WindowEvents, pump_events_of_window};
use crate::core_rendering::{create_shader_from_file, load_picture_and_convert_it_to_pixel_format};
use crate::shaders::ShaderWaveVertex;

/// The picture of jarvis beside the program.
pub(crate) const PICTURE_FILE: &str = "graphics/jarvis.jpg";

/// Creates the GPU pipeline that draws sprites on the unit quad with a vertex and a fragment
/// shader, blended over what is drawn.
///
/// Returns `None` when a shader or the pipeline could not be created.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the pipeline is created in one procedure, as in the Odin code"
)]
pub(crate) fn create_quad_pipeline(
    gpu_device: &Gpu,
    name: &str,
    vertex_shader_file: &str,
    fragment_shader_file: &str,
    vertex_inputs: SpriteVertexInputs,
    color_target_format: wgpu::TextureFormat,
) -> Option<wgpu::RenderPipeline> {
    let vertex_shader = create_shader_from_file(gpu_device, vertex_shader_file)?;
    let fragment_shader = create_shader_from_file(gpu_device, fragment_shader_file)?;

    let uniform_bind_group_layout =
        gpu_device
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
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
            });
    let sampler_bind_group_layout =
        gpu_device
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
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
    let pipeline_layout =
        gpu_device
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[
                    Some(&uniform_bind_group_layout),
                    Some(&sampler_bind_group_layout),
                ],
                immediate_size: 0,
            });

    let sprite_vertex_layout = create_sprite_vertex_layout(vertex_inputs);
    let [quad_description, instance_description] = sprite_vertex_layout.buffer_descriptions;
    let quad_attributes = sprite_vertex_layout.wgpu_attributes_of_slot(QUAD_VERTEX_BUFFER_SLOT);
    let instance_attributes =
        sprite_vertex_layout.wgpu_attributes_of_slot(SPRITE_INSTANCE_BUFFER_SLOT);
    let vertex_buffer_descriptions = [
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

    const ALPHA_BLEND_STATE: wgpu::BlendState = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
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
                buffers: &vertex_buffer_descriptions,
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
        tracing::error!("jarvis | the GPU graphics pipeline {name} could not be created: {error}");
        return None;
    }

    Some(result)
}

/// Creates the window, the GPU, the surface of the window and the renderer of the picture.
///
/// Returns `None` when one of them could not be created.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the window and the graphics are created in one procedure, as in the Odin code"
)]
pub(crate) fn create_window_and_graphics(
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    projection_size: IVec2,
    directory_of_the_program: &str,
    shader_directory_of_the_program: &str,
) -> Option<(RenderConfiguration, Renderer)> {
    /// Creates the window when winit resumes, and keeps the events of the window that winit hands
    /// over meanwhile for the first frame.
    #[derive(Debug)]
    struct WindowCreation<'a> {
        /// The attributes of the window to create when winit resumes.
        attributes_of_the_window: Option<WindowAttributes>,
        /// The window winit created, or why it could not.
        window: Option<Result<Arc<Window>, OsError>>,
        /// The events of the window for the first frame.
        window_events: &'a mut WindowEvents,
    }

    impl ApplicationHandler for WindowCreation<'_> {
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

    let (Ok(width), Ok(height)) = (
        u32::try_from(projection_size.x),
        u32::try_from(projection_size.y),
    ) else {
        tracing::error!(
            "jarvis | the window could not be created: the size {projection_size} is negative"
        );
        return None;
    };

    let mut window_creation = WindowCreation {
        attributes_of_the_window: Some(
            Window::default_attributes()
                .with_title(WINDOW_TITLE)
                .with_inner_size(PhysicalSize::new(width, height))
                .with_resizable(WINDOW_IS_RESIZABLE),
        ),
        window: None,
        window_events,
    };
    while window_creation.window.is_none() {
        if !pump_events_of_window(event_loop, &mut window_creation) {
            tracing::error!("jarvis | the window could not be created: winit stopped");
            return None;
        }
    }

    let window = match window_creation.window {
        Some(Ok(window)) => window,
        Some(Err(window_error)) => {
            tracing::error!("jarvis | the window could not be created: {window_error}");
            return None;
        }
        None => return None,
    };

    window.focus_window();

    if window.is_minimized() == Some(true) {
        window.set_minimized(false);
    }

    let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    instance_descriptor.backends = GPU_BACKENDS;
    let instance = wgpu::Instance::new(instance_descriptor);
    let surface = match instance.create_surface(Arc::clone(&window)) {
        Ok(surface) => surface,
        Err(surface_error) => {
            tracing::error!("jarvis | the GPU device could not claim the window: {surface_error}");
            return None;
        }
    };

    let Some((gpu_device, adapter)) = Gpu::new_on_instance(&instance, Some(&surface), WINDOW_TITLE)
    else {
        tracing::error!("jarvis | the GPU device could not be created");
        return None;
    };

    let capabilities = surface.get_capabilities(&adapter);

    const SWAPCHAIN_FORMATS: [wgpu::TextureFormat; 2] = [
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureFormat::Rgba8Unorm,
    ];
    let swapchain_format = SWAPCHAIN_FORMATS
        .into_iter()
        .find(|format| capabilities.formats.contains(format))
        .or_else(|| capabilities.formats.first().copied());
    let (Some(swapchain_format), Some(&alpha_mode)) =
        (swapchain_format, capabilities.alpha_modes.first())
    else {
        tracing::error!(
            "jarvis | the {} driver takes no swapchain format of the window",
            adapter.get_info().driver
        );
        return None;
    };

    let size = window.inner_size();

    const INTERFACE_PRESENT_MODE: wgpu::PresentMode = wgpu::PresentMode::Fifo;
    let surface_configuration = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: swapchain_format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: size.width,
        height: size.height,
        present_mode: INTERFACE_PRESENT_MODE,
        desired_maximum_frame_latency: 2,
        alpha_mode,
        view_formats: Vec::new(),
    };
    if size.width > 0 && size.height > 0 {
        surface.configure(&gpu_device.device, &surface_configuration);
    }

    const SPRITE_FRAGMENT_SHADER: &str = "sprite_fragment";
    const WAVE_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 3, 4, 6]);
    const WAVE_VERTEX_SHADER: &str = "wave_vertex";
    let wave_graphics_pipeline = create_quad_pipeline(
        &gpu_device,
        "jarvis picture wave",
        &determine_path_asset(
            shader_directory_of_the_program,
            &format!("{WAVE_VERTEX_SHADER}{SHADER_BINARY_EXTENSION}"),
        ),
        &determine_path_asset(
            shader_directory_of_the_program,
            &format!("{SPRITE_FRAGMENT_SHADER}{SHADER_BINARY_EXTENSION}"),
        ),
        WAVE_VERTEX_INPUTS,
        swapchain_format,
    )?;

    let picture_surface = load_picture_and_convert_it_to_pixel_format(&format!(
        "{directory_of_the_program}/{PICTURE_FILE}"
    ))?;

    let surfaces_atlases = [image::DynamicImage::ImageRgba8(picture_surface)];
    let atlas_array = create_atlas_array(
        &gpu_device,
        &surfaces_atlases,
        ATLAS_FORMAT,
        "jarvis atlas array",
    )?;

    const SAMPLER_FILTER: wgpu::FilterMode = wgpu::FilterMode::Linear;
    const SAMPLER_MIPMAP_MODE: wgpu::MipmapFilterMode = wgpu::MipmapFilterMode::Linear;
    let sampler = gpu_device.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("jarvis sampler"),
        address_mode_u: SAMPLER_ADDRESS_MODE,
        address_mode_v: SAMPLER_ADDRESS_MODE,
        address_mode_w: SAMPLER_ADDRESS_MODE,
        mag_filter: SAMPLER_FILTER,
        min_filter: SAMPLER_FILTER,
        mipmap_filter: SAMPLER_MIPMAP_MODE,
        ..wgpu::SamplerDescriptor::default()
    });

    let quad_geometry = create_quad_geometry(&gpu_device, "jarvis quad")?;

    let uniform_buffer = gpu_device.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("jarvis picture wave"),
        size: size_of::<ShaderWaveVertex>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let renderer = Renderer::new(
        PicturePass::new(
            wave_graphics_pipeline,
            WavePipeline::default(),
            Vec::new(),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "jarvis picture waves"),
            FColor::new(0.0, 0.0, 0.0, 0.0),
            sampler,
            quad_geometry,
            uniform_buffer,
        ),
        atlas_array,
    );

    let projection = glam::camera::rh::proj::opengl::orthographic(
        0.0,
        projection_size.as_vec2().x,
        projection_size.as_vec2().y,
        0.0,
        -1.0,
        1.0,
    );

    if !cfg!(debug_assertions) {
        window.set_minimized(true);
    }

    let render_configuration = RenderConfiguration::new(
        projection_size,
        window,
        gpu_device,
        surface,
        surface_configuration,
        projection,
    );

    Some((render_configuration, renderer))
}
