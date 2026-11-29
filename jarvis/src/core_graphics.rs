//! The window, the GPU and the passes jarvis draws with.

use std::sync::Arc;

use fenrir_utils::asset_management::AtlasArray;
use fenrir_utils::graphics::{Gpu, InstanceBuffer, QuadGeometry, SpriteInstance};
use fenrir_utils::types::FColor;
use glam::{IVec2, Mat4};
use winit::window::Window;

use crate::shaders::ShaderWaveVertex;

/// The pass that draws the picture of jarvis with the wave shader.
#[derive(Debug)]
pub(crate) struct PicturePass {
    /// The GPU pipeline of the wave shader.
    pub(crate) wave_graphics_pipeline: wgpu::RenderPipeline,
    /// The uniform data of the wave shader.
    pub(crate) wave_pipeline: WavePipeline,
    /// The sprites the pass draws this frame.
    pub(crate) waves: Vec<SpriteInstance>,
    /// The GPU buffer of the sprites.
    pub(crate) waves_buffer: InstanceBuffer,
    /// The color the pass clears the window with.
    pub(crate) picture_clear_color: FColor,
    /// The sampler of the atlases.
    pub(crate) sampler: wgpu::Sampler,
    /// The unit quad every sprite is drawn on.
    pub(crate) quad_geometry: QuadGeometry,
    /// The GPU buffer the uniform data of the wave vertex shader is pushed to, which SDL kept
    /// inside its command buffer.
    pub(crate) uniform_buffer: wgpu::Buffer,
}

impl PicturePass {
    /// Creates the pass of the picture.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "same parameters as the Odin procedure, and the uniform buffer wgpu needs"
    )]
    pub(crate) const fn new(
        wave_graphics_pipeline: wgpu::RenderPipeline,
        wave_pipeline: WavePipeline,
        waves: Vec<SpriteInstance>,
        waves_buffer: InstanceBuffer,
        picture_clear_color: FColor,
        sampler: wgpu::Sampler,
        quad_geometry: QuadGeometry,
        uniform_buffer: wgpu::Buffer,
    ) -> Self {
        Self {
            wave_graphics_pipeline,
            wave_pipeline,
            waves,
            waves_buffer,
            picture_clear_color,
            sampler,
            quad_geometry,
            uniform_buffer,
        }
    }
}

/// The window, the GPU, its surface and the projection jarvis draws in.
#[derive(Debug)]
pub(crate) struct RenderConfiguration {
    /// The size of the projection in its own units.
    pub(crate) projection_size: IVec2,
    /// The window.
    pub(crate) window: Arc<Window>,
    /// The GPU.
    pub(crate) gpu_device: Gpu,
    /// The surface of the window, the swapchain that SDL kept inside the GPU device.
    pub(crate) surface: wgpu::Surface<'static>,
    /// How the surface is configured.
    pub(crate) surface_configuration: wgpu::SurfaceConfiguration,
    /// The matrix from the projection to the screen.
    pub(crate) projection: Mat4,
}

impl RenderConfiguration {
    /// Creates a render configuration.
    ///
    /// # Panics
    ///
    /// Panics when the projection size is not greater than 0.
    #[must_use]
    pub(crate) fn new(
        projection_size: IVec2,
        window: Arc<Window>,
        gpu_device: Gpu,
        surface: wgpu::Surface<'static>,
        surface_configuration: wgpu::SurfaceConfiguration,
        projection: Mat4,
    ) -> Self {
        assert!(
            projection_size.x > 0 && projection_size.y > 0,
            "the projection size {projection_size} of a render configuration is not greater than 0"
        );

        Self {
            projection_size,
            window,
            gpu_device,
            surface,
            surface_configuration,
            projection,
        }
    }
}

/// The passes and the atlases jarvis draws with.
#[derive(Debug)]
pub(crate) struct Renderer {
    /// The pass of the picture.
    pub(crate) picture: PicturePass,
    /// The atlases.
    pub(crate) atlases: AtlasArray,
}

impl Renderer {
    /// Creates a renderer.
    #[must_use]
    pub(crate) const fn new(picture: PicturePass, atlases: AtlasArray) -> Self {
        Self { picture, atlases }
    }
}

/// The uniform data of the shaders of the wave pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WavePipeline {
    /// The uniform block of the vertex shader.
    pub(crate) vertex_shader: ShaderWaveVertex,
}
