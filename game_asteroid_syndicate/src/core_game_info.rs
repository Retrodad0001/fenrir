//! The state of the whole game.

use fenrir_utils::graphics::create_instance_buffer;
use fenrir_utils::types::Camera2D;
use glam::IVec2;

use crate::core_game_settings::GameSettings;
use crate::core_graphics::{
    AnalogPass, AnalogPipeline, RenderConfiguration, Renderer, SpritePipeline, UiPass, WorldPass,
};
use crate::core_scenes::SceneKind;
use crate::effect_analog::AnalogEffect;

/// The state of the whole game.
pub(crate) struct GameInfo<'gpu> {
    /// The window, the GPU and the layout of the screen.
    pub(crate) render_configuration: RenderConfiguration<'gpu>,
    /// The settings of the game.
    pub(crate) settings: GameSettings,
    /// The camera of the game.
    pub(crate) camera: Camera2D,
    /// Whether the player asked to quit.
    pub(crate) quit_requested: bool,
    /// Whether the play scene is paused.
    pub(crate) paused: bool,
    /// The scene the game shows, or `None` before the game is set up.
    pub(crate) current_scene: Option<SceneKind>,
    /// What the game draws with.
    pub(crate) renderer: Renderer,
    /// The size of the window.
    pub(crate) window_size: IVec2,
    /// The size of the window in pixels.
    pub(crate) window_pixel_size: IVec2,
    /// Whether the window is minimized: the frame is not drawn then.
    pub(crate) window_minimized: bool,
}

impl<'gpu> GameInfo<'gpu> {
    /// Creates a game whose fields hold nothing yet, as a game of the Odin version holds zero
    /// values before it is set up: without a window, a GPU or a scene.
    #[must_use]
    pub(crate) fn new(render_configuration: RenderConfiguration<'gpu>) -> Self {
        let empty_instance_buffer = || create_instance_buffer(wgpu::BufferUsages::empty(), "");

        Self {
            render_configuration,
            settings: GameSettings::default(),
            camera: Camera2D {
                corner: IVec2::ZERO,
                zoom_factor: 0.0,
            },
            quit_requested: false,
            paused: false,
            current_scene: None,
            renderer: Renderer::new(
                WorldPass::new(
                    None,
                    SpritePipeline::default(),
                    None,
                    Vec::new(),
                    empty_instance_buffer(),
                ),
                UiPass::new(
                    None,
                    SpritePipeline::default(),
                    Vec::new(),
                    empty_instance_buffer(),
                ),
                AnalogPass::new(None, AnalogPipeline::default(), AnalogEffect::default()),
                None,
                None,
                None,
                None,
                IVec2::ZERO,
            ),
            window_size: IVec2::ZERO,
            window_pixel_size: IVec2::ZERO,
            window_minimized: false,
        }
    }
}
