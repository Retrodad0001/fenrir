//! Dimpact retro chill game: the player drops bombs in a maze of walls to break the walls and to
//! end the slimes, the skeletons, the necromancers and their bats, and walks through the door to
//! the next level, up to level 40.

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the list of every sprite frame jarvis writes is only read by the render test of the atlas sprites"
    )
)]
mod atlas_generated;
mod atlas_sprites_generated;
mod core_asset_management;
mod core_debug;
mod core_entities;
mod core_game_info;
mod core_game_settings;
mod core_graphics;
mod core_input;
mod core_input_frame;
mod core_rendering;
mod core_scenes;
mod process_scene;
mod scene_game;
mod scene_game_debug;
mod scene_game_won;
mod scene_game_won_debug;
mod scene_startup;
mod scene_startup_debug;
mod scenes;
mod shaders;
mod view;
mod world_constants;

#[cfg(test)]
mod render_test_helpers;
#[cfg(test)]
mod test_helper;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::io::Cursor;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use fenrir_utils::asset_management::{AtlasArray, Pack, find_asset_in_pack, load_pack_from_bytes};
use fenrir_utils::graphics::{COLOR_COMPONENT_MAX, FRAME_HISTORY_MAX, Gpu, create_instance_buffer};
use fenrir_utils::physics::{FRAMES_PER_SECOND, NANOSECONDS_PER_SECOND, TICKS_PER_SECOND};
use fenrir_utils::types::{Camera2D, FRect};
use glam::{IVec2, Vec2};
use rodio::Source;
use winit::event_loop::EventLoop;

use crate::core_debug::{
    DebugInterface, move_camera_of_debug_view, start_logging_and_sdl, try_start_debug_interface,
};
use crate::core_game_info::{GameInfo, LevelOutcomeKind, MusicRequestKind, PauseKind, SoundOfGame};
use crate::core_game_settings::{GameSettings, SETTINGS_AT_START};
use crate::core_graphics::{
    BombOfPreviousTick, EnemyOfPreviousTick, Font, Logo, OverlayPass, ParticleOfPreviousTick,
    PostPass, PostPipeline, PreviousTick, PreviousTickOfGame, PreviousTickOfStartup, QuitChoice,
    Renderer, SpritePipeline, UiPass, WorldPass, create_camera_of_zero_value, read_gpu_of_game,
    read_layer_size_of_atlases,
};
use crate::core_input::{Input, InputCommand, WindowEvents};
use crate::core_input_frame::{
    calculate_wheel_notches, get_input_from_player, move_commands_of_the_frame_into_the_tick_input,
};
use crate::core_rendering::{
    FONT_COUNT, GraphicsKind, LOGO_MAX, build_font_pages_at_scale_of_window,
    calculate_place_of_button_of_end_screen, calculate_places_of_buttons_of_quit_question,
    calculate_places_of_menu_choices, clear_lists_of_renderer, describe_graphics,
    try_create_atlases, try_set_up_graphics,
};
use crate::core_scenes::SceneKind;
use crate::process_scene::{
    apply_result_of_scene_game, clear_requests_of_tick, process_quit_question_of_scene_game,
};
use crate::scene_game::{
    scene_game_draw, scene_game_render_frame, scene_game_update, start_a_new_game_on_game_screen,
};
use crate::scene_game_debug::scene_game_debug_draw;
use crate::scene_game_won::{
    SceneGameWonLook, scene_game_won_draw, scene_game_won_render_frame, scene_game_won_update,
};
use crate::scene_game_won_debug::scene_game_won_debug_draw;
use crate::scene_startup::{
    MenuChoice, SceneStartupLook, scene_startup_draw, scene_startup_render_frame,
    scene_startup_update,
};
use crate::scene_startup_debug::scene_startup_debug_draw;
use crate::scenes::{
    determine_scene_name_based_on_game_info, read_world_state_of_game,
    return_to_menu_of_startup_scene, switch_world_to_scene_of_startup,
};
use crate::view::{
    CAMERA_ZOOM_AT_THE_START, determine_scene_camera_based_on_scene_kind,
    determine_view_camera_based_on_debug_info,
};

/// The title of the game, which the log and the pack carry.
pub(crate) const GAME_TITLE: &str = "dimpact_chill_game";
/// The version of the game.
pub(crate) const GAME_VERSION: &str = "0.9";
/// How many button kinds there are.
pub(crate) const BUTTON_KIND_COUNT: usize = 3;
/// How many menu items there are.
pub(crate) const MENU_CHOICE_KIND_COUNT: usize = 2;
/// Every menu item, in the order of the enum.
pub(crate) const MENU_CHOICE_KINDS: [MenuChoiceKind; MENU_CHOICE_KIND_COUNT] =
    [MenuChoiceKind::StartGame, MenuChoiceKind::QuitGame];
/// How many answers the quit question has.
pub(crate) const QUIT_CHOICE_KIND_COUNT: usize = 2;
/// Every answer of the quit question, in the order of the enum.
pub(crate) const QUIT_CHOICE_KINDS: [QuitChoiceKind; QUIT_CHOICE_KIND_COUNT] =
    [QuitChoiceKind::Yes, QuitChoiceKind::Continue];
/// How many sound kinds there are.
pub(crate) const SOUND_KIND_COUNT: usize = 7;
/// Every sound kind, in the order of the enum.
pub(crate) const SOUND_KINDS: [SoundKind; SOUND_KIND_COUNT] = [
    SoundKind::BombExplosion,
    SoundKind::Door,
    SoundKind::EnemyDeath,
    SoundKind::Footstep,
    SoundKind::NecromancerDeath,
    SoundKind::Pickup,
    SoundKind::PlayerDeath,
];

/// The application identifier of the game, passed to `start_logging_and_sdl`.
const APP_IDENTIFIER: &str = "com.retrodad.dimpact_chill_game";

/// The buttons of the end screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ButtonKind {
    /// The level of the start again, after a lost game.
    Restart,
    /// The next level, after a won level.
    NextLevel,
    /// Back to the menu, after the game is won.
    GoToMenu,
}

/// Returns the value of a button in an array with a value per button.
#[must_use]
pub(crate) const fn read_of_button_kind<T>(
    values: &[T; BUTTON_KIND_COUNT],
    button_kind: ButtonKind,
) -> &T {
    match button_kind {
        ButtonKind::Restart => &values[0],
        ButtonKind::NextLevel => &values[1],
        ButtonKind::GoToMenu => &values[2],
    }
}

/// The state of the debug interface.
#[derive(Debug)]
pub(crate) struct DebugInfo {
    /// Whether the debug interface has started.
    pub(crate) ui_started: bool,
    /// Whether the colliders are drawn over the world.
    pub(crate) colliders_visible: bool,
    /// Whether the switch of the colliders was clicked in the last frame.
    pub(crate) collisions_toggle_clicked: bool,
    /// The times of the last frames.
    pub(crate) frame_statistics: FrameStatistics,
    /// The camera of the debug view.
    pub(crate) debug_camera: Camera2D,
    /// The egui interface, which stands in for the imgui context, or `None` when it has not
    /// started.
    pub(crate) interface: Option<DebugInterface>,
}

impl Default for DebugInfo {
    fn default() -> Self {
        Self::new(
            false,
            false,
            false,
            FrameStatistics::default(),
            create_camera_of_zero_value(),
        )
    }
}

impl DebugInfo {
    /// Creates the state of the debug interface, without its egui interface.
    #[must_use]
    #[expect(
        clippy::large_types_passed_by_value,
        reason = "same parameters as the Odin procedure, which takes the statistics by value"
    )]
    pub(crate) const fn new(
        ui_started: bool,
        colliders_visible: bool,
        collisions_toggle_clicked: bool,
        frame_statistics: FrameStatistics,
        debug_camera: Camera2D,
    ) -> Self {
        Self {
            ui_started,
            colliders_visible,
            collisions_toggle_clicked,
            frame_statistics,
            debug_camera,
            interface: None,
        }
    }
}

/// The times of the last frames and the frames of the last second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FrameStatistics {
    /// How long the ticks and the drawing of the last frames took.
    pub(crate) durations_of_the_frames: [DurationsOfFrame; FRAME_HISTORY_MAX],
    /// Where the next frame time is written.
    pub(crate) frame_duration_index: usize,
    /// The frames drawn in the last whole second.
    pub(crate) frames_per_second: u32,
}

impl Default for FrameStatistics {
    fn default() -> Self {
        Self {
            durations_of_the_frames: [DurationsOfFrame::default(); FRAME_HISTORY_MAX],
            frame_duration_index: 0,
            frames_per_second: 0,
        }
    }
}

/// How long the ticks and the drawing of a frame took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DurationsOfFrame {
    /// How long the ticks of the frame took.
    pub(crate) tick_duration_ns: u32,
    /// How long the drawing of the frame took.
    pub(crate) render_duration_ns: u32,
}

/// The items of the menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MenuChoiceKind {
    /// Start a game.
    #[default]
    StartGame,
    /// Quit the game.
    QuitGame,
}

/// Returns the value of a menu item in an array with a value per menu item.
#[must_use]
pub(crate) const fn read_of_menu_choice_kind<T>(
    values: &[T; MENU_CHOICE_KIND_COUNT],
    menu_choice: MenuChoiceKind,
) -> &T {
    match menu_choice {
        MenuChoiceKind::StartGame => &values[0],
        MenuChoiceKind::QuitGame => &values[1],
    }
}

/// Returns the place of a menu item in the menu, from 0 at the top.
#[must_use]
pub(crate) const fn calculate_index_of_menu_choice(menu_choice: MenuChoiceKind) -> usize {
    match menu_choice {
        MenuChoiceKind::StartGame => 0,
        MenuChoiceKind::QuitGame => 1,
    }
}

/// The answers of the quit question.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum QuitChoiceKind {
    /// Leave the game for the menu.
    #[default]
    Yes,
    /// Go on with the game.
    Continue,
}

/// Returns the value of an answer of the quit question in an array with a value per answer.
#[must_use]
pub(crate) const fn read_of_quit_choice_kind<T>(
    values: &[T; QUIT_CHOICE_KIND_COUNT],
    quit_choice: QuitChoiceKind,
) -> &T {
    match quit_choice {
        QuitChoiceKind::Yes => &values[0],
        QuitChoiceKind::Continue => &values[1],
    }
}

/// Returns the place of an answer of the quit question, from 0 at the top.
#[must_use]
pub(crate) const fn calculate_index_of_quit_choice(quit_choice: QuitChoiceKind) -> usize {
    match quit_choice {
        QuitChoiceKind::Yes => 0,
        QuitChoiceKind::Continue => 1,
    }
}

/// The sounds of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SoundKind {
    /// A bomb explodes.
    BombExplosion,
    /// The player reaches the door.
    Door,
    /// A slime, a skeleton or a bat dies.
    EnemyDeath,
    /// The player takes a step.
    Footstep,
    /// A necromancer dies.
    NecromancerDeath,
    /// The player takes a pickup.
    Pickup,
    /// The player loses a life.
    PlayerDeath,
}

/// Returns the place of a sound kind in an array with a value per sound kind.
#[must_use]
pub(crate) const fn calculate_index_of_sound_kind(sound_kind: SoundKind) -> usize {
    match sound_kind {
        SoundKind::BombExplosion => 0,
        SoundKind::Door => 1,
        SoundKind::EnemyDeath => 2,
        SoundKind::Footstep => 3,
        SoundKind::NecromancerDeath => 4,
        SoundKind::Pickup => 5,
        SoundKind::PlayerDeath => 6,
    }
}

/// Adds a sound to the sounds of a tick, as `+= {sound_kind}` on the `bit_set` of the Odin code.
pub(crate) fn add_sound_to_play(
    sounds_to_play: &mut [bool; SOUND_KIND_COUNT],
    sound_kind: SoundKind,
) {
    if let Some(sound_to_play) = sounds_to_play.get_mut(calculate_index_of_sound_kind(sound_kind)) {
        *sound_to_play = true;
    }
}

/// Returns whether a sound of the game plays after the tick, as `sound_kind in sounds_to_play` of
/// the Odin code.
#[must_use]
pub(crate) fn is_sound_to_play(
    sounds: &[SoundOfGame; SOUND_KIND_COUNT],
    sound_kind: SoundKind,
) -> bool {
    sounds
        .get(calculate_index_of_sound_kind(sound_kind))
        .is_some_and(|sound| sound.to_play)
}

/// A sound of the pack, decoded once to play as often as it is needed.
pub(crate) type SoundOfPack = rodio::source::Buffered<rodio::Decoder<Cursor<Vec<u8>>>>;

#[expect(
    clippy::too_many_lines,
    reason = "the loop of the game stays in main, as in the Odin code"
)]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "the nanoseconds of a frame keep enough precision in f32 and i64, as the Odin code converts them"
)]
fn main() -> ExitCode {
    let clock = Instant::now();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();

    let mut event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(event_loop_error) => {
            start_logging_and_sdl(GAME_TITLE, APP_IDENTIFIER, GAME_VERSION);
            tracing::error!("dimpact_chill_game | winit could not be started: {event_loop_error}");
            return ExitCode::FAILURE;
        }
    };

    let game_initialized = try_initialize(
        &mut game,
        GAME_TITLE,
        GraphicsKind::Window {
            event_loop: &mut event_loop,
            window_events: &mut window_events,
        },
    );
    if !game_initialized {
        tracing::error!("dimpact_chill_game | the game could not be set up");
        tracing::debug!("dimpact_chill_game | quit");
        return ExitCode::FAILURE;
    }

    set_up_game(&mut game);
    let nanoseconds_per_second: u64 = NANOSECONDS_PER_SECOND.unsigned_abs();
    let frame_ns = nanoseconds_per_second / u64::from(FRAMES_PER_SECOND.unsigned_abs());
    let tick_ns = nanoseconds_per_second / u64::from(TICKS_PER_SECOND.unsigned_abs());
    let ticks_ns_loop_start = read_ticks_ns(clock);
    let mut frame_deadline = ticks_ns_loop_start + frame_ns;
    let mut tick_deadline = ticks_ns_loop_start;
    let mut ticks_ns_second_start = ticks_ns_loop_start;
    let mut frames_drawn_in_the_second: u32 = 0;

    let mut frame_input = Input::new();
    let mut tick_input = Input::new();

    loop {
        get_input_from_player(
            game.debug_enabled,
            &mut game.debug_info,
            game.current_scene.as_ref(),
            game.render_configuration.screen_look.game.hud_height,
            game.render_configuration.projection_size,
            game.render_configuration.font_page_format,
            game.render_configuration.font_page_width,
            game.render_configuration.font_page_padding,
            game.render_configuration.font_page_leading,
            Some(&mut event_loop),
            &mut window_events,
            game.render_configuration.window.as_deref(),
            game.render_configuration.window_size_without_window,
            &mut game.window_size,
            &mut game.window_pixel_size,
            &mut game.window_minimized,
            game.render_configuration
                .gpu_device
                .as_ref()
                .map(read_gpu_of_game),
            game.render_configuration.atlas_surface.as_ref(),
            &game.render_configuration.logos,
            &mut game.render_configuration.fonts,
            &game.asset_pack,
            &mut game.renderer.atlases,
            game.places_of_the_buttons,
            game.render_configuration.screen_look.startup.menu_choices,
            game.render_configuration.screen_look.quit_choices,
            &mut frame_input,
        );
        move_commands_of_the_frame_into_the_tick_input(&frame_input.commands, &mut tick_input);
        apply_debug_on_off_request(
            &mut game.debug_enabled,
            &mut game.debug_info,
            game.camera,
            game.current_scene.as_ref(),
            &tick_input.commands,
        );
        if tick_input
            .commands
            .contains(&InputCommand::RequestCloseWindow)
        {
            tracing::debug!("dimpact_chill_game | quit requested: the window was closed");
            break;
        }

        let mut quit_requested = false;
        let mut ticks_ns_of_the_ticks: u64 = 0;
        let mut ticks_run = 0;

        const TICKS_PER_FRAME_MAX: i32 = 4;
        while ticks_run < TICKS_PER_FRAME_MAX && read_ticks_ns(clock) >= tick_deadline {
            let ticks_ns_tick_start = read_ticks_ns(clock);
            game.renderer.previous_tick =
                store_previous_tick_of_scene(game.current_scene.as_ref(), game.camera, game.level);
            let hud_height = game.render_configuration.screen_look.game.hud_height;
            let projection_size = game.render_configuration.projection_size;
            update(&mut game, hud_height, projection_size, &tick_input.commands);
            ticks_ns_of_the_ticks += read_ticks_ns(clock) - ticks_ns_tick_start;
            tick_input.commands.clear();
            tick_deadline += tick_ns;
            ticks_run += 1;

            play_sounds_and_music_of_tick(
                game.audio_mixer.as_ref(),
                &mut game.sounds,
                &mut game.music_track,
                game.music_game_screen.as_ref(),
                game.music_request,
            );

            if game.quit_requested {
                tracing::debug!("dimpact_chill_game | quit requested: the player pressed escape");
                quit_requested = true;
                break;
            }

            if game.menu_chosen && game.menu_choice == MenuChoiceKind::QuitGame {
                tracing::debug!(
                    "dimpact_chill_game | quit requested: the player chose quit in the menu"
                );
                quit_requested = true;
                break;
            }
        }

        if quit_requested {
            break;
        }

        let ticks_ns_after_the_ticks = read_ticks_ns(clock);
        if ticks_ns_after_the_ticks >= tick_deadline {
            tick_deadline = ticks_ns_after_the_ticks + tick_ns;
        }

        let ticks_ns_render_start = read_ticks_ns(clock);
        let alpha_of_the_frame = ((ticks_ns_render_start as i64
            - (tick_deadline as i64 - tick_ns as i64)) as f32
            / tick_ns as f32)
            .clamp(0.0, 1.0);
        if !game.window_minimized {
            let previous_tick = game.renderer.previous_tick;
            draw(
                &mut game,
                (ticks_ns_render_start as f64 / nanoseconds_per_second as f64) as f32,
                previous_tick,
                alpha_of_the_frame,
            );
            frames_drawn_in_the_second += 1;
        }

        let ticks_ns_frame_end = read_ticks_ns(clock);
        game.debug_info.frame_statistics = store_durations_of_frame(
            game.debug_info.frame_statistics,
            u32::try_from(ticks_ns_of_the_ticks).unwrap_or(u32::MAX),
            u32::try_from(ticks_ns_frame_end - ticks_ns_render_start).unwrap_or(u32::MAX),
        );
        if ticks_ns_frame_end - ticks_ns_second_start >= nanoseconds_per_second {
            game.debug_info.frame_statistics.frames_per_second = frames_drawn_in_the_second;
            frames_drawn_in_the_second = 0;
            ticks_ns_second_start += nanoseconds_per_second;
            if ticks_ns_frame_end - ticks_ns_second_start >= nanoseconds_per_second {
                ticks_ns_second_start = ticks_ns_frame_end;
            }
        }

        let ticks_ns_frame_ready = read_ticks_ns(clock);
        if ticks_ns_frame_ready < frame_deadline {
            std::thread::sleep(Duration::from_nanos(frame_deadline - ticks_ns_frame_ready));
        }

        frame_deadline += frame_ns;
        if ticks_ns_frame_ready > frame_deadline {
            frame_deadline = ticks_ns_frame_ready + frame_ns;
        }
    }

    tracing::debug!("dimpact_chill_game | the game has stopped");
    tracing::debug!("dimpact_chill_game | quit");

    ExitCode::SUCCESS
}

/// Gives the game its settings and its camera, and sets the progress, the requests and the
/// debug interface back to the start of a game, without a scene.
pub(crate) fn setup_game(game: &mut GameInfo<'_>, game_settings: GameSettings, camera: Camera2D) {
    game.settings = game_settings;
    game.camera = camera;
    game.quit_requested = false;
    game.music_request = MusicRequestKind::None;
    game.quit_choice = QuitChoiceKind::Continue;
    game.menu_choice = MenuChoiceKind::StartGame;
    game.menu_chosen = false;
    game.pause = PauseKind::None;
    game.level_outcome = LevelOutcomeKind::None;
    game.level = game_settings.level_at_the_start;
    game.shake = 0;
    game.enemies_left = 0;
    game.lives_left = game_settings.lives_at_the_start;
    game.bomb_limit = game_settings.bombs_lit_at_a_time;
    game.renderer.previous_tick = None;
    for sound in &mut game.sounds {
        sound.to_play = false;
    }
    game.debug_enabled = false;
    let interface = game.debug_info.interface.take();
    game.debug_info = DebugInfo::new(false, true, false, FrameStatistics::default(), camera);
    game.debug_info.interface = interface;
    game.current_scene = None;
}

/// Returns where the targets of the pointer lie: the items of the menu with their places, the
/// buttons of the end screens and the answers of the quit question with their places.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn calculate_places_of_targets(
    title_y: f32,
    menu_item_spacing: f32,
    quit_choices: [QuitChoice; QUIT_CHOICE_KIND_COUNT],
    startup_look: SceneStartupLook,
    game_won_look: SceneGameWonLook,
    next_level_button_text: &str,
    restart_button_text: &str,
    projection_size: IVec2,
    fonts: &[Font; FONT_COUNT],
) -> (
    [MenuChoice; MENU_CHOICE_KIND_COUNT],
    [FRect; BUTTON_KIND_COUNT],
    [QuitChoice; QUIT_CHOICE_KIND_COUNT],
) {
    const MENU_LINES_BETWEEN_THE_TITLE_AND_THE_FIRST_ITEM: f32 = 2.0;
    #[expect(
        clippy::suboptimal_flops,
        reason = "the multiply and the add round apart, as in the Odin code"
    )]
    let menu_first_item_y =
        title_y + MENU_LINES_BETWEEN_THE_TITLE_AND_THE_FIRST_ITEM * menu_item_spacing;
    let menu_choices = calculate_places_of_menu_choices(
        startup_look,
        menu_first_item_y,
        menu_item_spacing,
        fonts,
        projection_size,
    );
    let places_of_the_buttons = [
        calculate_place_of_button_of_end_screen(
            0,
            restart_button_text,
            menu_item_spacing,
            fonts,
            projection_size,
        ),
        calculate_place_of_button_of_end_screen(
            0,
            next_level_button_text,
            menu_item_spacing,
            fonts,
            projection_size,
        ),
        calculate_place_of_button_of_end_screen(
            0,
            game_won_look.go_to_menu_button_text,
            menu_item_spacing,
            fonts,
            projection_size,
        ),
    ];
    let quit_choices = calculate_places_of_buttons_of_quit_question(
        quit_choices,
        menu_item_spacing,
        fonts,
        projection_size,
    );

    (menu_choices, places_of_the_buttons, quit_choices)
}

/// Draws a frame of the scene of the game between the last tick and this one by alpha: the
/// sprites of the scene, the debug interface and the passes. The Odin procedure takes the
/// renderer and the parts of the render configuration beside the game they belong to; Rust lets
/// one mutable game hand them out, so they are read from the game.
#[expect(
    clippy::too_many_lines,
    reason = "the frame is drawn in one procedure, as in the Odin code"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "the nanoseconds of a second keep enough precision in f32, as the Odin code converts them"
)]
#[expect(
    clippy::large_types_passed_by_value,
    reason = "same parameters as the Odin procedure, which takes the previous tick by value"
)]
pub(crate) fn draw(
    game: &mut GameInfo<'_>,
    time_in_seconds: f32,
    previous_tick: Option<PreviousTick>,
    alpha: f32,
) {
    let nanoseconds_per_second = NANOSECONDS_PER_SECOND as f32;

    clear_lists_of_renderer(
        &mut game.renderer.world.sprites,
        &mut game.renderer.post.frames,
        &mut game.renderer.post.pipeline,
        &mut game.renderer.overlay.sprites,
        &mut game.renderer.ui.sprites,
    );
    let mut previous_tick_of_the_game: Option<PreviousTickOfGame> = None;
    let mut parade_tick_of_the_previous_tick: Option<i32> = None;
    let mut camera_between_the_ticks = game.camera;
    let mut camera_fraction = Vec2::new(0.0, 0.0);
    match game.current_scene.as_ref() {
        Some(SceneKind::Startup(scene_state)) => {
            if let Some(PreviousTick::OfStartup(previous_tick_of_the_startup)) = previous_tick {
                let ticks_since_the_previous_tick =
                    scene_state.world_state.parade_tick - previous_tick_of_the_startup.parade_tick;
                if (0..=1).contains(&ticks_since_the_previous_tick) {
                    parade_tick_of_the_previous_tick =
                        Some(previous_tick_of_the_startup.parade_tick);
                }
            }
        }
        Some(SceneKind::GameWon(_)) | None => {}
        Some(SceneKind::Game(scene_state)) => {
            if let Some(PreviousTick::OfGame(previous_tick_of_the_level)) = previous_tick {
                let ticks_since_the_previous_tick = scene_state.world_state.ticks_of_the_level
                    - previous_tick_of_the_level.ticks_of_the_level;
                if previous_tick_of_the_level.level == game.level
                    && (0..=1).contains(&ticks_since_the_previous_tick)
                {
                    if ticks_since_the_previous_tick == 1 {
                        previous_tick_of_the_game = Some(previous_tick_of_the_level);
                    }
                    let corner_of_the_previous_tick =
                        previous_tick_of_the_level.camera.corner.as_vec2();
                    let corner_between_the_ticks = corner_of_the_previous_tick
                        + (game.camera.corner.as_vec2() - corner_of_the_previous_tick) * alpha;
                    camera_between_the_ticks = Camera2D::new(
                        corner_between_the_ticks.round().as_ivec2(),
                        game.camera.zoom_factor,
                    );
                    camera_fraction =
                        corner_between_the_ticks - camera_between_the_ticks.corner.as_vec2();
                }
            }
        }
    }
    if game.debug_enabled {
        camera_fraction = Vec2::new(0.0, 0.0);
    }
    let debug_interface_shown = game.debug_info.ui_started && game.debug_enabled;
    let camera_of_the_view = determine_view_camera_based_on_debug_info(
        game.debug_enabled,
        game.debug_info.debug_camera,
        camera_between_the_ticks,
        game.current_scene.as_ref(),
    );

    let render_configuration = &mut game.render_configuration;
    let screen_look = render_configuration.screen_look;
    let projection_size = render_configuration.projection_size;
    let frame_format = render_configuration.frame_format;
    let logos = &render_configuration.logos;
    let projection = render_configuration.projection;
    let window_size_without_window = render_configuration.window_size_without_window;
    let gpu_device = render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game);
    let window = render_configuration.window.as_deref();
    let surface = render_configuration.surface.as_mut();
    let fonts = &render_configuration.fonts;
    let layer_size = read_layer_size_of_atlases(game.renderer.atlases.as_ref());
    match game.current_scene.as_ref() {
        Some(SceneKind::Startup(scene_state)) => {
            scene_startup_draw(
                &mut game.renderer.ui.camera,
                &mut game.renderer.ui.sprites,
                layer_size,
                scene_state.world_state.parade_tick,
                parade_tick_of_the_previous_tick,
                alpha,
                screen_look.title,
                screen_look.title_y,
                screen_look.title_color,
                screen_look.marked_color,
                screen_look.unmarked_color,
                screen_look.startup,
                game.menu_choice,
                game.settings.animation_ticks,
                game.settings.enemy_size,
                game.settings.player_size,
                camera_of_the_view,
                logos,
                projection_size,
                fonts,
            );
            scene_startup_debug_draw(
                &mut game.debug_info,
                game.debug_enabled,
                game.current_scene.as_ref(),
                screen_look.title,
                nanoseconds_per_second,
                COLOR_COMPONENT_MAX,
            );
            scene_startup_render_frame(
                &mut game.renderer,
                gpu_device,
                window,
                surface,
                window_size_without_window,
                frame_format,
                projection,
                screen_look.background_color,
                debug_interface_shown,
                &mut game.debug_info,
            );
        }
        Some(SceneKind::GameWon(_)) => {
            scene_game_won_draw(
                &mut game.renderer.ui.camera,
                &mut game.renderer.ui.sprites,
                layer_size,
                screen_look.background_color,
                screen_look.menu_item_spacing,
                screen_look.marked_color,
                screen_look.game_won,
                camera_of_the_view,
                projection_size,
                fonts,
            );
            scene_game_won_debug_draw(
                &mut game.debug_info,
                game.debug_enabled,
                game.current_scene.as_ref(),
                screen_look.title,
                nanoseconds_per_second,
                COLOR_COMPONENT_MAX,
            );
            scene_game_won_render_frame(
                &mut game.renderer,
                gpu_device,
                window,
                surface,
                window_size_without_window,
                frame_format,
                projection,
                screen_look.background_color,
                debug_interface_shown,
                &mut game.debug_info,
            );
        }
        Some(SceneKind::Game(scene_state)) => {
            let world_state = &scene_state.world_state;
            scene_game_draw(
                &mut game.renderer,
                camera_fraction,
                world_state,
                previous_tick_of_the_game,
                alpha,
                screen_look.background_color,
                screen_look.menu_item_spacing,
                screen_look.marked_color,
                screen_look.unmarked_color,
                screen_look.quit_choices,
                screen_look.game,
                game.settings.animation_ticks,
                game.settings.bomb_fuse_ticks,
                game.settings.bomb_size,
                game.settings.enemy_hits_to_die,
                game.debug_info.colliders_visible,
                game.debug_enabled,
                game.shake,
                game.lives_left,
                game.bomb_limit,
                game.level,
                game.enemies_left,
                game.level_outcome,
                game.quit_choice,
                game.pause,
                camera_of_the_view,
                logos,
                projection_size,
                fonts,
            );
            scene_game_debug_draw(
                &mut game.debug_info,
                game.debug_enabled,
                game.current_scene.as_ref(),
                world_state.player.collider,
                world_state.player.velocity,
                world_state.player.max_speed,
                world_state.level_grid.door,
                world_state
                    .enemies
                    .get(..world_state.enemy_count)
                    .unwrap_or(&[]),
                world_state.events.capacity(),
                screen_look.title,
                nanoseconds_per_second,
                COLOR_COMPONENT_MAX,
            );
            scene_game_render_frame(
                &mut game.renderer,
                gpu_device,
                window,
                surface,
                window_size_without_window,
                frame_format,
                projection,
                screen_look.background_color,
                debug_interface_shown,
                &mut game.debug_info,
                time_in_seconds,
            );
        }
        None => {}
    }
}

/// Plays the sounds of a tick on their tracks, and stops or starts the music, which loops on its
/// track. As `mix.PlayTrack` and `mix.StopTrack`, a sound starts again from its beginning and the
/// music stops at once without waiting: the track is put back by a new track of the mixer, which
/// stops what the old one played. A rodio `Player` that clears or stops waits on the audio thread
/// before it plays the next source, which would hold up the tick.
pub(crate) fn play_sounds_and_music_of_tick(
    audio_mixer: Option<&rodio::MixerDeviceSink>,
    sounds: &mut [SoundOfGame; SOUND_KIND_COUNT],
    music_track: &mut Option<rodio::Player>,
    music_game_screen: Option<&Arc<[u8]>>,
    music_request: MusicRequestKind,
) {
    let Some(audio_mixer) = audio_mixer else {
        return;
    };

    for sound_kind in SOUND_KINDS {
        if !is_sound_to_play(sounds, sound_kind) {
            continue;
        }

        let Some(sound_of_the_game) = sounds.get_mut(calculate_index_of_sound_kind(sound_kind))
        else {
            continue;
        };
        let Some(sound) = &sound_of_the_game.sound else {
            continue;
        };

        if sound_of_the_game.track.is_none() {
            tracing::warn!(
                "dimpact_chill_game | the sound {sound_kind:?} could not be played: it has no track"
            );
            continue;
        }

        let track_of_the_sound = create_track_of_sound(audio_mixer);
        track_of_the_sound.append(sound.clone());
        sound_of_the_game.track = Some(track_of_the_sound);
    }

    if music_request != MusicRequestKind::None {
        if music_track.is_none() {
            tracing::warn!("dimpact_chill_game | the music could not be stopped: it has no track");
            return;
        }

        *music_track = Some(rodio::Player::connect_new(audio_mixer.mixer()));
    }

    let (Some(music_game_screen), Some(music_track)) = (music_game_screen, music_track.as_ref())
    else {
        return;
    };
    if music_request != MusicRequestKind::Start {
        return;
    }

    let music = match rodio::Decoder::new_looped(Cursor::new(Arc::clone(music_game_screen))) {
        Ok(music) => music,
        Err(decoder_error) => {
            tracing::warn!(
                "dimpact_chill_game | the music could not be put on its track, so it does not play: {decoder_error}"
            );
            return;
        }
    };

    const MUSIC_VOLUME: f32 = 0.2688;
    music_track.set_volume(MUSIC_VOLUME);
    music_track.append(music);
    music_track.play();
}

/// Loads the music and the sounds of the pack when the audio has started, works out where the
/// targets of the pointer lie, and switches to the startup scene.
pub(crate) fn set_up_game(game: &mut GameInfo<'_>) {
    if game.audio_mixer.is_some() {
        const MUSIC_GAME_SCREEN_FILE: &str = "music/music_game_screen.mp3";
        if let Some(bytes_of_the_music) =
            find_asset_in_pack(&game.asset_pack, MUSIC_GAME_SCREEN_FILE)
        {
            let bytes_music: Arc<[u8]> = Arc::from(bytes_of_the_music);
            match rodio::Decoder::new(Cursor::new(Arc::clone(&bytes_music))) {
                Ok(_) => {
                    let byte_count_of_the_music = bytes_music.len();
                    game.music_game_screen = Some(bytes_music);
                    tracing::debug!(
                        "dimpact_chill_game | the music {MUSIC_GAME_SCREEN_FILE} of {byte_count_of_the_music} bytes is loaded from memory"
                    );
                }
                Err(decoder_error) => {
                    tracing::warn!(
                        "dimpact_chill_game | the music {MUSIC_GAME_SCREEN_FILE} could not be loaded from memory: {decoder_error}"
                    );
                }
            }
        } else {
            tracing::warn!(
                "dimpact_chill_game | the music {MUSIC_GAME_SCREEN_FILE} is not in the pack, so it is not loaded"
            );
        }

        const SOUND_FILES: [&str; SOUND_KIND_COUNT] = [
            "sounds/bomb_explosion.wav",
            "sounds/door.wav",
            "sounds/enemy_death.wav",
            "sounds/footstep.wav",
            "sounds/necromancer_death.wav",
            "sounds/pickup.wav",
            "sounds/player_death.wav",
        ];
        for (file, sound_of_the_game) in SOUND_FILES.into_iter().zip(game.sounds.iter_mut()) {
            let Some(bytes_sound) = find_asset_in_pack(&game.asset_pack, file) else {
                tracing::warn!(
                    "dimpact_chill_game | the sound {file} is not in the pack, so it is not loaded"
                );
                continue;
            };

            let count_bytes_sound = bytes_sound.len();
            match rodio::Decoder::new(Cursor::new(bytes_sound)) {
                Ok(decoder) => sound_of_the_game.sound = Some(decoder.buffered()),
                Err(decoder_error) => {
                    tracing::warn!(
                        "dimpact_chill_game | the sound {file} could not be loaded from memory: {decoder_error}"
                    );
                    continue;
                }
            }

            tracing::debug!(
                "dimpact_chill_game | the sound {file} of {count_bytes_sound} bytes is loaded from memory"
            );
        }
    }

    tracing::debug!("dimpact_chill_game | starting the game");

    let screen_look = game.render_configuration.screen_look;
    (
        game.render_configuration.screen_look.startup.menu_choices,
        game.places_of_the_buttons,
        game.render_configuration.screen_look.quit_choices,
    ) = calculate_places_of_targets(
        screen_look.title_y,
        screen_look.menu_item_spacing,
        screen_look.quit_choices,
        screen_look.startup,
        screen_look.game_won,
        screen_look.game.next_level_button_text,
        screen_look.game.restart_button_text,
        game.render_configuration.projection_size,
        &game.render_configuration.fonts,
    );

    switch_world_to_scene_of_startup(&mut game.current_scene);

    let Some(scene_kind_name) =
        determine_scene_name_based_on_game_info(game.current_scene.as_ref())
    else {
        return;
    };

    tracing::debug!("dimpact_chill_game | the game started in the first scene: {scene_kind_name}");
}

/// Opens the audio device, a track for the music and a track for every sound, in the middle at
/// 80 percent of the volume.
///
/// Leaves the audio device `None` when it could not be opened, and the game then runs without
/// sound.
pub(crate) fn start_audio(
    audio_mixer: &mut Option<rodio::MixerDeviceSink>,
    music_track: &mut Option<rodio::Player>,
    sounds: &mut [SoundOfGame; SOUND_KIND_COUNT],
) {
    let mut mixer = match rodio::DeviceSinkBuilder::open_default_sink() {
        Ok(mixer) => mixer,
        Err(device_error) => {
            tracing::warn!(
                "dimpact_chill_game | the audio mixer could not be created, the game runs without sound: {device_error}"
            );
            return;
        }
    };
    mixer.log_on_drop(false);

    *music_track = Some(rodio::Player::connect_new(mixer.mixer()));
    for sound in sounds.iter_mut() {
        sound.track = Some(create_track_of_sound(&mixer));
    }
    *audio_mixer = Some(mixer);

    tracing::debug!(
        "dimpact_chill_game | the audio has started with one track for each of the {} sounds",
        sounds.len()
    );
}

/// Creates a track of a sound on the mixer, in the middle at 80 percent of the volume, as
/// `start_audio` of the Odin code sets up each track of a sound.
#[must_use]
fn create_track_of_sound(audio_mixer: &rodio::MixerDeviceSink) -> rodio::Player {
    let result = rodio::Player::connect_new(audio_mixer.mixer());

    const SOUND_VOLUME: f32 = 0.8;
    result.set_volume(SOUND_VOLUME);

    result
}

/// Writes the times of the ticks and the drawing of a frame to the statistics.
#[must_use]
#[expect(
    clippy::large_types_passed_by_value,
    reason = "the Odin procedure takes the statistics by value and returns them"
)]
pub(crate) fn store_durations_of_frame(
    frame_statistics: FrameStatistics,
    tick_duration_ns: u32,
    render_duration_ns: u32,
) -> FrameStatistics {
    let mut frame_statistics = frame_statistics;
    let index = frame_statistics.frame_duration_index;
    if let Some(durations_of_the_frame) = frame_statistics.durations_of_the_frames.get_mut(index) {
        *durations_of_the_frame = DurationsOfFrame {
            tick_duration_ns,
            render_duration_ns,
        };
    }
    frame_statistics.frame_duration_index = (index + 1) % FRAME_HISTORY_MAX;

    frame_statistics
}

/// Returns the world of the tick before the next one, to draw between the ticks.
#[must_use]
pub(crate) fn store_previous_tick_of_scene(
    scene_kind: Option<&SceneKind>,
    camera: Camera2D,
    level: i32,
) -> Option<PreviousTick> {
    match scene_kind {
        Some(SceneKind::Startup(scene_state)) => {
            Some(PreviousTick::OfStartup(PreviousTickOfStartup {
                parade_tick: scene_state.world_state.parade_tick,
            }))
        }
        Some(SceneKind::GameWon(_)) | None => None,
        Some(SceneKind::Game(scene_state)) => {
            let world_state = &scene_state.world_state;
            let mut result = PreviousTickOfGame {
                level,
                ticks_of_the_level: world_state.ticks_of_the_level,
                camera,
                bomb_count: world_state.bomb_count,
                player_corner: IVec2::new(
                    world_state.player.collider.x,
                    world_state.player.collider.y,
                ),
                enemy_count: world_state.enemy_count,
                particle_count: world_state.particle_count,
                ..PreviousTickOfGame::default()
            };
            for (bomb_of_the_previous_tick, bomb) in result
                .bombs
                .iter_mut()
                .zip(&world_state.bombs)
                .take(world_state.bomb_count)
            {
                *bomb_of_the_previous_tick = BombOfPreviousTick {
                    fuse_tick: bomb.fuse_tick,
                    lit: bomb.lit,
                };
            }
            for (enemy_of_the_previous_tick, enemy) in result
                .enemies
                .iter_mut()
                .zip(&world_state.enemies)
                .take(world_state.enemy_count)
            {
                *enemy_of_the_previous_tick = EnemyOfPreviousTick {
                    corner: IVec2::new(enemy.collider.x, enemy.collider.y),
                    kind: enemy.kind,
                    alive: enemy.alive,
                    animation_tick: enemy.animation_tick,
                };
            }
            for (particle_of_the_previous_tick, particle) in result
                .particles
                .iter_mut()
                .zip(&world_state.particles)
                .take(world_state.particle_count)
            {
                *particle_of_the_previous_tick = ParticleOfPreviousTick {
                    place: particle.place,
                    angle: particle.angle,
                    ticks_left: particle.ticks_left,
                    ticks_total: particle.ticks_total,
                };
            }

            Some(PreviousTick::OfGame(result))
        }
    }
}

/// Starts the log, loads the pack the program carries, sets up the graphics, gives the game the
/// settings of the start, starts the debug interface in a debug build and starts the audio.
///
/// Returns whether the game is set up.
#[must_use]
pub(crate) fn try_initialize<'gpu>(
    game: &mut GameInfo<'gpu>,
    title_log: &str,
    graphics_kind: GraphicsKind<'_, 'gpu>,
) -> bool {
    start_logging_and_sdl(title_log, APP_IDENTIFIER, GAME_VERSION);

    tracing::debug!("dimpact_chill_game | starting dimpact_chill_game");

    const BYTES_OF_THE_PACK: &[u8] = include_bytes!("../assets/dimpact_chill_game.fen_pack");
    let Some(asset_pack) = load_pack_from_bytes(BYTES_OF_THE_PACK.to_vec()) else {
        tracing::error!(
            "dimpact_chill_game | the pack the program carries is no pack of this version"
        );
        return false;
    };

    game.asset_pack = asset_pack;

    game.render_configuration = describe_graphics();
    game.renderer = Renderer::new(
        WorldPass::new(
            None,
            SpritePipeline::default(),
            None,
            create_camera_of_zero_value(),
            Vec2::ZERO,
            Vec::new(),
            create_instance_buffer(
                wgpu::BufferUsages::VERTEX,
                "dimpact_chill_game world sprites",
            ),
        ),
        PostPass::new(
            None,
            PostPipeline::default(),
            Vec::new(),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "dimpact_chill_game post frames"),
        ),
        OverlayPass::new(
            None,
            SpritePipeline::default(),
            create_camera_of_zero_value(),
            Vec2::ZERO,
            Vec::new(),
            create_instance_buffer(
                wgpu::BufferUsages::VERTEX,
                "dimpact_chill_game overlay sprites",
            ),
        ),
        UiPass::new(
            None,
            SpritePipeline::default(),
            create_camera_of_zero_value(),
            Vec::new(),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "dimpact_chill_game ui sprites"),
        ),
        None,
        None,
        None,
        None,
        IVec2::ZERO,
        None,
    );
    if !try_set_up_graphics(
        &mut game.render_configuration,
        &mut game.renderer,
        GAME_VERSION,
        &game.asset_pack,
        graphics_kind,
    ) {
        return false;
    }

    setup_game(
        game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    tracing::debug!(
        "dimpact_chill_game | the game seed is {}",
        game.settings.seed
    );

    if cfg!(debug_assertions) {
        game.debug_info.interface = try_start_debug_interface(
            game.render_configuration.frame_format,
            game.render_configuration.window.as_deref(),
            game.render_configuration
                .gpu_device
                .as_ref()
                .map(read_gpu_of_game),
        );
        game.debug_info.ui_started = game.debug_info.interface.is_some();
    }

    start_audio(
        &mut game.audio_mixer,
        &mut game.music_track,
        &mut game.sounds,
    );

    true
}

/// Runs a tick of the scene of the game with the commands of the tick, and switches the scene
/// when it asks for it.
pub(crate) fn update(
    game: &mut GameInfo<'_>,
    hud_height: f32,
    projection_size: IVec2,
    commands: &VecDeque<InputCommand>,
) {
    clear_requests_of_tick(
        &mut game.quit_requested,
        &mut game.music_request,
        &mut game.sounds,
    );

    match game.current_scene.take() {
        Some(SceneKind::Startup(mut scene_state)) => {
            game.quit_requested = commands.contains(&InputCommand::QuitRequested);
            let result = scene_startup_update(
                &mut scene_state.world_state.parade_tick,
                commands,
                game.menu_choice,
            );
            game.current_scene = Some(SceneKind::Startup(scene_state));
            if !game.quit_requested {
                game.menu_choice = result.menu_choice;
                game.menu_chosen = result.menu_chosen;
            }

            if game.menu_chosen && game.menu_choice == MenuChoiceKind::StartGame {
                let settings = game.settings;
                game.level = settings.level_at_the_start;
                start_a_new_game_on_game_screen(
                    game,
                    settings.bombs_lit_at_a_time,
                    settings.enemies_per_level,
                    settings.enemy_hits_to_die,
                    settings.enemy_max_speed_meters_per_second,
                    settings.enemy_size,
                    settings.level_at_the_start,
                    settings.lives_at_the_start,
                    settings.necromancer_spawn_ticks,
                    settings.player_max_speed_meters_per_second,
                    settings.player_size,
                    settings.seed,
                    false,
                );
            }
        }
        Some(SceneKind::GameWon(scene_state)) => {
            game.current_scene = Some(SceneKind::GameWon(scene_state));
            game.quit_requested = commands.contains(&InputCommand::QuitRequested);
            if game.quit_requested {
                return;
            }

            let result = scene_game_won_update(commands);
            if result.go_to_menu_requested {
                return_to_menu_of_startup_scene(
                    &mut game.current_scene,
                    &mut game.menu_chosen,
                    &mut game.music_request,
                );
            }
        }
        Some(SceneKind::Game(scene_state)) => {
            game.current_scene = Some(SceneKind::Game(scene_state));
            if !process_quit_question_of_scene_game(
                &mut game.pause,
                &mut game.quit_choice,
                &mut game.current_scene,
                &mut game.menu_chosen,
                &mut game.music_request,
                commands,
            ) {
                return;
            }

            let Some(SceneKind::Game(mut scene_state)) = game.current_scene.take() else {
                return;
            };
            let settings = game.settings;
            let result = scene_game_update(&mut scene_state.world_state, commands, settings, game);
            let collider_player = scene_state.world_state.player.collider;
            let level_size = scene_state.world_state.level_grid.level_size;
            game.current_scene = Some(SceneKind::Game(scene_state));
            apply_result_of_scene_game(
                game,
                settings.bombs_lit_at_a_time,
                settings.enemies_per_level,
                settings.enemy_hits_to_die,
                settings.enemy_max_speed_meters_per_second,
                settings.enemy_size,
                settings.level_at_the_start,
                settings.lives_at_the_start,
                settings.necromancer_spawn_ticks,
                settings.player_max_speed_meters_per_second,
                settings.player_size,
                settings.seed,
                result,
                collider_player,
                level_size,
                projection_size,
                hud_height,
            );
        }
        None => {}
    }
}

/// Shows or hides the debug interface when the commands ask for it and it has started; the
/// debug camera then starts at the camera of the scene.
pub(crate) fn apply_debug_on_off_request(
    debug_enabled: &mut bool,
    debug_info: &mut DebugInfo,
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
    commands: &VecDeque<InputCommand>,
) {
    if !debug_info.ui_started || !commands.contains(&InputCommand::RequestDebugOnOff) {
        return;
    }

    *debug_enabled = !*debug_enabled;
    if *debug_enabled {
        debug_info.debug_camera = determine_scene_camera_based_on_scene_kind(camera, scene_kind);
    }
}

/// Runs the controls of a frame: builds the font pages and the atlases again for a new size of
/// the window, switches the colliders, and drags and zooms the debug camera.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the values are set as the Odin procedure sets them"
)]
pub(crate) fn update_controls_frame(
    debug_enabled: bool,
    debug_info: &mut DebugInfo,
    scene_kind: Option<&SceneKind>,
    hud_height: f32,
    projection_size: IVec2,
    window_pixel_size: IVec2,
    font_page_format: wgpu::TextureFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    gpu_device: Option<&Gpu>,
    atlas_surface: Option<&image::RgbaImage>,
    logos: &[Logo; LOGO_MAX],
    fonts: &mut [Font; FONT_COUNT],
    asset_pack: &Pack,
    atlases: &mut Option<AtlasArray>,
    pointer: IVec2,
    drag: IVec2,
    frame_input: &Input,
) {
    if frame_input.commands.contains(&InputCommand::WindowResized) {
        let font_pages_rebuilt = build_font_pages_at_scale_of_window(
            window_pixel_size,
            projection_size,
            font_page_format,
            font_page_width,
            font_page_padding,
            font_page_leading,
            fonts,
            asset_pack,
        );
        if font_pages_rebuilt && let Some(gpu_device) = gpu_device {
            let _atlases_created =
                try_create_atlases(atlases, gpu_device, atlas_surface, logos, fonts);
        }
    }

    if !debug_info.ui_started {
        return;
    }

    if frame_input
        .commands
        .contains(&InputCommand::DebugToggleCollisionsOnOff)
    {
        debug_info.colliders_visible = !debug_info.colliders_visible;
    }

    let mut drag_of_the_debug_camera = IVec2::new(0, 0);
    if frame_input.commands.contains(&InputCommand::DebugMouseDrag) {
        drag_of_the_debug_camera = drag;
    }

    let level_size = read_world_state_of_game(scene_kind)
        .map(|world_state_game| world_state_game.level_grid.level_size);

    debug_info.debug_camera = move_camera_of_debug_view(
        debug_enabled,
        debug_info.debug_camera,
        level_size,
        calculate_wheel_notches(&frame_input.commands),
        drag_of_the_debug_camera,
        pointer,
        projection_size,
        hud_height,
    );
}

/// Returns the nanoseconds since the clock started, or `u64::MAX` when they do not fit.
#[must_use]
fn read_ticks_ns(clock: Instant) -> u64 {
    u64::try_from(clock.elapsed().as_nanos()).unwrap_or(u64::MAX)
}
