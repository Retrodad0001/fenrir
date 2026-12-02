//! The state of the whole game.

use fenrir_utils::graphics::create_instance_buffer;
use fenrir_utils::types::{Camera2D, FColor};
use glam::IVec2;

use crate::core_debug::DebugInfo;
use crate::core_game_settings::GameSettings;
use crate::core_graphics::{
    OldTvPipeline, PreviousTick, RenderConfiguration, Renderer, SpritesPipeline, UiPipeline,
    WavePipeline,
};
use crate::core_graphics::{PostPass, UiPass, WorldPass};
use crate::core_scenes::SceneKind;
use crate::{SOUND_KIND_COUNT, SoundOfKind, SoundOfPack};

/// Whether the game is played, paused or lost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GameStatusKind {
    /// The game is played.
    #[default]
    Playing,
    /// The game is paused.
    Paused,
    /// The game is lost.
    Lost,
}

/// Who scored the goal of a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ScorerKind {
    /// Nobody.
    #[default]
    None,
    /// The player.
    Player,
    /// The ai.
    Ai,
}

/// The state of the whole game.
pub(crate) struct GameInfo<'gpu> {
    /// The window, the GPU and the layout of the screen.
    pub(crate) render_configuration: RenderConfiguration<'gpu>,
    /// The settings of the game.
    pub(crate) settings: GameSettings,
    /// The camera of the game.
    pub(crate) camera: Camera2D,
    /// The size of the window.
    pub(crate) window_size: IVec2,
    /// The size of the window in pixels.
    pub(crate) window_pixel_size: IVec2,
    /// Whether the window is minimized: the frame is not drawn then.
    pub(crate) window_minimized: bool,
    /// Whether the game is played, paused or lost.
    pub(crate) status: GameStatusKind,
    /// The goals of the ai.
    pub(crate) goals_ai: i32,
    /// The goals of the player.
    pub(crate) goals_player: i32,
    /// Who scored the goal of the last tick.
    pub(crate) scorer: ScorerKind,
    /// The level.
    pub(crate) level: i32,
    /// The wins of the player at this level.
    pub(crate) wins: i32,
    /// Whether the player asked to quit.
    pub(crate) quit_requested: bool,
    /// Every sound kind: whether the last tick plays it and its track.
    pub(crate) sounds: [SoundOfKind; SOUND_KIND_COUNT],
    /// The scene the game shows.
    pub(crate) current_scene: Option<SceneKind>,
    /// What the game draws with.
    pub(crate) renderer: Renderer,
    /// The audio device, or `None` when the game runs without sound.
    pub(crate) mixer: Option<rodio::MixerDeviceSink>,
    /// The sound of a paddle hit, or `None` when it is not loaded.
    pub(crate) sound_paddle_hit: Option<SoundOfPack>,
    /// Whether the debug interface is shown.
    pub(crate) debug_enabled: bool,
    /// The state of the debug interface.
    pub(crate) debug_info: DebugInfo,
}

impl<'gpu> GameInfo<'gpu> {
    /// Creates a game whose fields hold nothing yet, as a game of the Odin version holds zero
    /// values before it is set up: without a window, a GPU, a scene or sound.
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
            window_size: IVec2::ZERO,
            window_pixel_size: IVec2::ZERO,
            window_minimized: false,
            status: GameStatusKind::Playing,
            goals_ai: 0,
            goals_player: 0,
            scorer: ScorerKind::None,
            level: 0,
            wins: 0,
            quit_requested: false,
            sounds: Default::default(),
            current_scene: None,
            renderer: Renderer::new(
                WorldPass::new(
                    None,
                    SpritesPipeline::default(),
                    None,
                    WavePipeline::default(),
                    None,
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    empty_instance_buffer(),
                    empty_instance_buffer(),
                    empty_instance_buffer(),
                    FColor::default(),
                    FColor::default(),
                    FColor::default(),
                ),
                UiPass::new(
                    None,
                    UiPipeline::default(),
                    Vec::new(),
                    empty_instance_buffer(),
                    "",
                    FColor::default(),
                    FColor::default(),
                    0.0,
                    "",
                    "",
                ),
                PostPass::new(
                    None,
                    OldTvPipeline::default(),
                    Vec::new(),
                    empty_instance_buffer(),
                    FColor::default(),
                    0.0,
                ),
                None,
                None,
                None,
                None,
                IVec2::ZERO,
                PreviousTick::default(),
            ),
            mixer: None,
            sound_paddle_hit: None,
            debug_enabled: false,
            debug_info: DebugInfo::default(),
        }
    }
}
