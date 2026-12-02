//! The state of the whole demo.

use fenrir_utils::graphics::create_instance_buffer;
use fenrir_utils::types::{Camera2D, FColor};
use glam::IVec2;

use crate::core_game_settings::GameSettings;
use crate::core_graphics::{
    CompositePass, CompositePipeline, LightPass, LightPipeline, OverlayPass, OverlayPipeline,
    PreviousTick, RenderConfiguration, Renderer, ShadowPass, WallPictureUpdate, WorldPass,
};
use crate::core_scenes::SceneKind;

/// The state of the whole demo.
pub(crate) struct GameInfo<'gpu> {
    /// The window, the GPU and the look of the scenes.
    pub(crate) render_configuration: RenderConfiguration<'gpu>,
    /// The scene the demo shows.
    pub(crate) current_scene: Option<SceneKind>,
    /// The camera of the demo.
    pub(crate) camera: Camera2D,
    /// Whether the world is paused.
    pub(crate) paused: bool,
    /// The settings of the demo.
    pub(crate) settings: GameSettings,
    /// What the demo draws with.
    pub(crate) renderer: Renderer,
    /// The size of the window.
    pub(crate) window_size: IVec2,
    /// The size of the window in pixels.
    pub(crate) window_pixel_size: IVec2,
    /// Whether the window is minimized: the frame is not drawn then.
    pub(crate) window_minimized: bool,
}

impl<'gpu> GameInfo<'gpu> {
    /// Creates a demo whose fields hold nothing yet, as a demo of the Odin version holds zero
    /// values before it is set up: without a window, a GPU or a scene.
    #[must_use]
    pub(crate) fn new(render_configuration: RenderConfiguration<'gpu>) -> Self {
        let empty_instance_buffer = || create_instance_buffer(wgpu::BufferUsages::empty(), "");

        Self {
            render_configuration,
            current_scene: None,
            camera: Camera2D {
                corner: IVec2::ZERO,
                zoom_factor: 0.0,
            },
            paused: false,
            settings: GameSettings::default(),
            renderer: Renderer::new(
                ShadowPass {
                    pipeline: None,
                    distance_buffer: None,
                    wall_picture_texture: None,
                    wall_picture_transfer_buffer: None,
                    wall_picture_transfer_capacity: 0,
                    wall_picture_format: wgpu::TextureFormat::R8Unorm,
                    shadow_step: 0.0,
                    shadow_thread_count: 0,
                    wall_pixels: Vec::new(),
                    wall_picture_update: WallPictureUpdate::default(),
                    scene_kind_name_drawn: "",
                },
                WorldPass::new(None, FColor::default()),
                LightPass {
                    render_pipeline: None,
                    pipeline: LightPipeline::default(),
                    target: None,
                    glows: Vec::new(),
                    torches: Vec::new(),
                    glows_buffer: empty_instance_buffer(),
                    torches_buffer: empty_instance_buffer(),
                    torch_beam_cosine: 0.0,
                    light_clear_color: FColor::default(),
                    light_format: wgpu::TextureFormat::Rgba16Float,
                },
                CompositePass::new(
                    None,
                    CompositePipeline::default(),
                    Vec::new(),
                    empty_instance_buffer(),
                    0.0,
                ),
                OverlayPass::new(
                    None,
                    OverlayPipeline::default(),
                    Vec::new(),
                    Vec::new(),
                    empty_instance_buffer(),
                    empty_instance_buffer(),
                ),
                None,
                None,
                None,
                None,
                IVec2::ZERO,
                PreviousTick::default(),
            ),
            window_size: IVec2::ZERO,
            window_pixel_size: IVec2::ZERO,
            window_minimized: false,
        }
    }
}
