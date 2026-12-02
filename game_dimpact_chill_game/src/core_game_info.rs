//! The state of the whole game: the settings, the camera, the progress, the scene, the renderer
//! and the audio.

use std::sync::Arc;

use fenrir_utils::asset_management::Pack;
use fenrir_utils::types::{Camera2D, FRect};
use glam::IVec2;

use crate::DebugInfo;
use crate::core_game_settings::GameSettings;
use crate::core_graphics::{RenderConfiguration, Renderer};
use crate::core_scenes::SceneKind;
use crate::{BUTTON_KIND_COUNT, MenuChoiceKind, QuitChoiceKind, SOUND_KIND_COUNT, SoundOfPack};

/// What the music does after a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MusicRequestKind {
    /// The music plays on as it does.
    #[default]
    None,
    /// The music starts from the beginning.
    Start,
    /// The music stops.
    Stop,
}

/// Whether the world of the game scene runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PauseKind {
    /// The world runs.
    #[default]
    None,
    /// The player paused the world.
    Paused,
    /// The world waits for the answer to the quit question.
    QuitQuestion,
}

/// How the level ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LevelOutcomeKind {
    /// The level runs.
    #[default]
    None,
    /// The player reached the door.
    Won,
    /// The player is out of lives.
    Lost,
}

/// The state of the whole game.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the window being minimized, the debug interface, the chosen menu and the quit request are independent of each other, not states of one thing"
)]
pub(crate) struct GameInfo<'gpu> {
    /// The assets of the game.
    pub(crate) asset_pack: Pack,
    /// The window, the GPU, the fonts and the look of the screens.
    pub(crate) render_configuration: RenderConfiguration<'gpu>,
    /// The settings of the game.
    pub(crate) settings: GameSettings,
    /// The camera that follows the player.
    pub(crate) camera: Camera2D,
    /// The size of the window.
    pub(crate) window_size: IVec2,
    /// The size of the window in pixels.
    pub(crate) window_pixel_size: IVec2,
    /// Whether the window is minimized: the frame is not drawn then.
    pub(crate) window_minimized: bool,
    /// Whether the player asked to quit in this tick.
    pub(crate) quit_requested: bool,
    /// What the music does after this tick.
    pub(crate) music_request: MusicRequestKind,
    /// The marked answer of the quit question.
    pub(crate) quit_choice: QuitChoiceKind,
    /// The marked item of the menu.
    pub(crate) menu_choice: MenuChoiceKind,
    /// Whether the marked item of the menu was chosen.
    pub(crate) menu_chosen: bool,
    /// Whether the world runs.
    pub(crate) pause: PauseKind,
    /// How the level ended.
    pub(crate) level_outcome: LevelOutcomeKind,
    /// The level of the game.
    pub(crate) level: i32,
    /// How strong the screen shakes, in fixed point.
    pub(crate) shake: i32,
    /// The enemies left in the level.
    pub(crate) enemies_left: i32,
    /// The lives left of the player.
    pub(crate) lives_left: i32,
    /// How many bombs the player lights at a time.
    pub(crate) bomb_limit: i32,
    /// Whether the debug interface shows.
    pub(crate) debug_enabled: bool,
    /// The state of the debug interface.
    pub(crate) debug_info: DebugInfo,
    /// The scene the game shows, or `None` before the game is set up.
    pub(crate) current_scene: Option<SceneKind>,
    /// What the game draws with.
    pub(crate) renderer: Renderer,
    /// The audio device, or `None` when the game runs without sound.
    pub(crate) audio_mixer: Option<rodio::MixerDeviceSink>,
    /// The track of the music.
    pub(crate) music_track: Option<rodio::Player>,
    /// The music of the game screen, decoded from its bytes each time it starts, as SDL mixer
    /// streams it.
    pub(crate) music_game_screen: Option<Arc<[u8]>>,
    /// Every sound, with its track and whether it plays after this tick.
    pub(crate) sounds: [SoundOfGame; SOUND_KIND_COUNT],
    /// Where the buttons of the end screens lie.
    pub(crate) places_of_the_buttons: [FRect; BUTTON_KIND_COUNT],
}

impl Default for GameInfo<'_> {
    fn default() -> Self {
        Self {
            asset_pack: Pack::default(),
            render_configuration: RenderConfiguration::default(),
            settings: GameSettings::default(),
            camera: Camera2D {
                corner: IVec2::ZERO,
                zoom_factor: 0.0,
            },
            window_size: IVec2::ZERO,
            window_pixel_size: IVec2::ZERO,
            window_minimized: false,
            quit_requested: false,
            music_request: MusicRequestKind::None,
            quit_choice: QuitChoiceKind::Yes,
            menu_choice: MenuChoiceKind::StartGame,
            menu_chosen: false,
            pause: PauseKind::None,
            level_outcome: LevelOutcomeKind::None,
            level: 0,
            shake: 0,
            enemies_left: 0,
            lives_left: 0,
            bomb_limit: 0,
            debug_enabled: false,
            debug_info: DebugInfo::default(),
            current_scene: None,
            renderer: Renderer::default(),
            audio_mixer: None,
            music_track: None,
            music_game_screen: None,
            sounds: Default::default(),
            places_of_the_buttons: [FRect::default(); BUTTON_KIND_COUNT],
        }
    }
}

/// A sound of the game: whether it plays after this tick, its track and the sound itself.
#[derive(Default)]
pub(crate) struct SoundOfGame {
    /// Whether the sound plays after this tick.
    pub(crate) to_play: bool,
    /// The track of the sound.
    pub(crate) track: Option<rodio::Player>,
    /// The sound, decoded once to play as often as it is needed.
    pub(crate) sound: Option<SoundOfPack>,
}
