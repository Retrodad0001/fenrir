//! Pong: a paddle game against the computer, drawn with an old tv look.
//!
//! The player moves the left paddle with the up and down keys, the ai moves the right one. Three
//! wins in a row take the player a level higher, a goal of the ai takes the player a level lower,
//! and below the lowest level the game is lost.

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "jarvis writes the list of every sprite frame, which only the tests of the Odin version walk"
    )
)]
mod atlas_generated;
mod atlas_sprites_generated;
mod core_asset_management;
mod core_console_logging;
mod core_debug;
mod core_entities;
mod core_game_info;
mod core_game_settings;
mod core_graphics;
mod core_input;
mod core_rendering;
mod core_scenes;
mod scene_game;
mod scene_startup;
mod shaders;

#[cfg(test)]
mod test_helper;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::io::Cursor;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use fenrir_utils::asset_management::{Pack, find_asset_in_pack, load_pack_from_bytes};
use fenrir_utils::graphics::{Gpu, create_instance_buffer};
use fenrir_utils::physics::{
    FRAMES_PER_SECOND, MILLISECONDS_PER_SECOND, NANOSECONDS_PER_SECOND, TICKS_PER_SECOND,
};
use fenrir_utils::types::{Camera2D, FColor};
use glam::{IVec2, Vec2};
use rodio::Source;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::EventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::Window;

use crate::core_console_logging::{start_logging, stop_logging};
use crate::core_debug::{
    DebugInfo, FrameStatistics, build_frame_of_debug_interface, process_command_of_debug_interface,
    process_command_of_debug_view, process_event_of_debug_interface, store_durations_of_frame,
    try_start_debug_interface,
};
use crate::core_game_info::{GameInfo, GameStatusKind, ScorerKind};
use crate::core_game_settings::{GameSettings, SETTINGS_AT_START};
use crate::core_graphics::{
    Glyph, OldTvPipeline, PreviousTick, RenderConfiguration, Renderer, SpritesPipeline,
    SurfaceOfWindow, UiPipeline, WavePipeline, read_gpu_of_game,
};
use crate::core_graphics::{PostPass, UiPass, WorldPass};
use crate::core_input::{
    Input, InputCommand, InputDevices, InputEvent, MouseButtonKind, WindowEvents,
    pump_events_of_window, start_frame_of_mouse_of_debug_interface,
    update_input_devices_with_event,
};
use crate::core_rendering::{
    GraphicsKind, calculate_place_on_screen, calculate_places_of_menu_choices,
    clear_lists_of_renderer, configure_surface_of_window, describe_render_configuration,
    try_fit_frame_textures_to_size, try_set_up_graphics,
};
use crate::core_scenes::{SceneKind, SceneRequestKind, determine_scene_of_tick_based_on_scene};
use crate::scene_game::{
    scene_game_draw, scene_game_render_frame, scene_game_update, start_a_new_game_from_first_level,
};
use crate::scene_startup::{
    scene_startup_draw, scene_startup_render_frame, scene_startup_update,
    switch_world_to_scene_startup,
};

/// The title of the game, which the window and the log carry.
pub(crate) const GAME_TITLE: &str = "PONG";
/// The version of the game.
pub(crate) const GAME_VERSION: &str = "0.8";
/// How many sound kinds there are.
pub(crate) const SOUND_KIND_COUNT: usize = 2;

/// The keys that move the paddle down and select the menu item below.
const SCANCODES_DOWN: [KeyCode; 2] = [KeyCode::ArrowDown, KeyCode::KeyS];
/// The keys that move the paddle up and select the menu item above.
const SCANCODES_UP: [KeyCode; 2] = [KeyCode::ArrowUp, KeyCode::KeyW];

/// The items of the menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuChoiceKind {
    /// Start a game.
    StartGame,
    /// Quit the game.
    QuitGame,
}

/// Every menu item, in the order of the enum.
pub(crate) const MENU_CHOICE_KINDS: [MenuChoiceKind; 2] =
    [MenuChoiceKind::StartGame, MenuChoiceKind::QuitGame];

/// Returns the value of a menu item in an array with a value per menu item.
#[must_use]
pub(crate) const fn read_menu_choice<T>(menu_choices: &[T; 2], menu_choice: MenuChoiceKind) -> &T {
    match menu_choice {
        MenuChoiceKind::StartGame => &menu_choices[0],
        MenuChoiceKind::QuitGame => &menu_choices[1],
    }
}

/// Returns the place of a menu item in the menu, from 0 at the top.
#[must_use]
pub(crate) const fn calculate_index_of_menu_choice(menu_choice: MenuChoiceKind) -> i32 {
    match menu_choice {
        MenuChoiceKind::StartGame => 0,
        MenuChoiceKind::QuitGame => 1,
    }
}

/// The sounds of pong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SoundKind {
    /// The ball hits the paddle of the ai, which plays on the right.
    PaddleHitAi,
    /// The ball hits the paddle of the player, which plays on the left.
    PaddleHitPlayer,
}

/// Every sound kind, in the order of the enum.
pub(crate) const SOUND_KINDS: [SoundKind; SOUND_KIND_COUNT] =
    [SoundKind::PaddleHitAi, SoundKind::PaddleHitPlayer];

/// Returns the place of a sound kind in an array with a value per sound kind.
#[must_use]
pub(crate) const fn calculate_index_of_sound_kind(sound_kind: SoundKind) -> usize {
    match sound_kind {
        SoundKind::PaddleHitAi => 0,
        SoundKind::PaddleHitPlayer => 1,
    }
}

/// Adds a sound to the sounds of a tick.
pub(crate) fn add_sound_to_play(
    sounds_to_play: &mut [bool; SOUND_KIND_COUNT],
    sound_kind: SoundKind,
) {
    if let Some(sound_to_play) = sounds_to_play.get_mut(calculate_index_of_sound_kind(sound_kind)) {
        *sound_to_play = true;
    }
}

/// Returns whether the last tick plays a sound.
#[must_use]
pub(crate) fn is_sound_to_play(
    sounds: &[SoundOfKind; SOUND_KIND_COUNT],
    sound_kind: SoundKind,
) -> bool {
    sounds
        .get(calculate_index_of_sound_kind(sound_kind))
        .is_some_and(|sound| sound.to_play)
}

/// A sound of the pack, decoded once to play as often as it is needed.
pub(crate) type SoundOfPack = rodio::source::Buffered<rodio::Decoder<Cursor<Vec<u8>>>>;

/// The player of a sound and how loud it plays on the left and on the right.
pub(crate) struct Track {
    /// The player.
    pub(crate) player: rodio::Player,
    /// The gains on the left and on the right.
    pub(crate) gains: [f32; 2],
}

/// A sound kind of the game: whether the last tick plays it and the track it plays on.
#[derive(Default)]
pub(crate) struct SoundOfKind {
    /// Whether the last tick plays the sound.
    pub(crate) to_play: bool,
    /// The track of the sound, or `None` when it is not created.
    pub(crate) track: Option<Track>,
}

#[expect(
    clippy::too_many_lines,
    reason = "the loop of pong stays in main, as in the Odin code"
)]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the nanoseconds of a tick and the milliseconds of a game keep enough precision in f32"
)]
fn main() -> ExitCode {
    let clock = Instant::now();
    let mut game = GameInfo::new(describe_render_configuration());
    let mut window_events = WindowEvents::default();

    let mut event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(event_loop_error) => {
            start_logging(GAME_TITLE, GAME_VERSION);
            tracing::error!("pong | winit could not be started: {event_loop_error}");
            return ExitCode::FAILURE;
        }
    };

    let Some(asset_pack) = try_initialize(
        &mut game,
        GAME_TITLE,
        GraphicsKind::Window {
            event_loop: &mut event_loop,
            window_events: &mut window_events,
        },
    ) else {
        tracing::error!("pong | the game could not be set up");
        stop_logging();
        return ExitCode::FAILURE;
    };

    // TODO check roland : load all assets in one proc at beginning with name : load_all_asset::proc for all games and jarvis, playing sound or music should not be part of that new proc
    start_audio_and_load_sound(
        &asset_pack,
        &mut game.mixer,
        &mut game.sound_paddle_hit,
        &mut game.sounds,
    );

    if cfg!(debug_assertions) {
        game.debug_info = DebugInfo::new(
            try_start_debug_interface(
                game.render_configuration.window.as_deref(),
                game.render_configuration
                    .gpu_device
                    .as_ref()
                    .map(read_gpu_of_game),
            ),
            true,
            false,
            false,
            FrameStatistics::default(),
            game.camera,
        );
    }

    let frame_ns =
        NANOSECONDS_PER_SECOND.unsigned_abs() / u64::from(FRAMES_PER_SECOND.unsigned_abs());
    let tick_ns =
        NANOSECONDS_PER_SECOND.unsigned_abs() / u64::from(TICKS_PER_SECOND.unsigned_abs());
    let ticks_ns_loop_start = read_ticks_ns(clock);
    let mut frame_deadline = ticks_ns_loop_start + frame_ns;
    let mut tick_deadline = ticks_ns_loop_start;

    let mut input = Input::new(VecDeque::new());
    let mut commands_waiting_for_tick = VecDeque::new();
    let mut commands_of_tick = VecDeque::new();
    let mut input_devices = InputDevices::default();

    loop {
        get_input_from_player(
            &mut input,
            &mut event_loop,
            &mut window_events,
            &mut input_devices,
            &mut game.renderer,
            game.render_configuration
                .gpu_device
                .as_ref()
                .map(read_gpu_of_game),
            game.render_configuration.surface.as_mut(),
            game.render_configuration.window.as_deref(),
            &mut game.debug_info,
            game.debug_enabled,
            &mut game.window_size,
            &mut game.window_pixel_size,
            &mut game.window_minimized,
            game.render_configuration.projection_size,
            &game.render_configuration.menu_texts,
            game.render_configuration.font_page.line_height,
            game.render_configuration.menu_title_y,
            game.render_configuration.menu_item_spacing,
            &game.render_configuration.font_page.glyphs,
            game.camera,
            game.current_scene.as_ref(),
        );

        if cfg!(debug_assertions) {
            for command in &input.commands {
                process_command_of_debug_interface(
                    &mut game.debug_enabled,
                    &mut game.debug_info,
                    *command,
                );
            }
        }

        if input.commands.contains(&InputCommand::RequestCloseWindow) {
            break;
        }

        let index_first_command_of_frame = commands_waiting_for_tick.len();
        commands_waiting_for_tick.extend(input.commands.iter().copied());

        let ticks_ns_tick_start = read_ticks_ns(clock);
        let mut ticks_run_in_frame = 0;

        const TICKS_CAUGHT_UP_PER_FRAME_MAX: i32 = 4;
        while ticks_run_in_frame < TICKS_CAUGHT_UP_PER_FRAME_MAX
            && ticks_ns_tick_start + frame_ns / 2 >= tick_deadline
        {
            game.renderer.previous_tick =
                read_previous_tick_of_game(game.current_scene.as_ref(), game.status);
            fill_commands_of_tick(
                &mut commands_of_tick,
                &commands_waiting_for_tick,
                index_first_command_of_frame,
                ticks_run_in_frame == 0,
            );
            update(&mut game, &commands_of_tick);
            commands_of_tick.clear();

            for sound_kind in SOUND_KINDS {
                if !is_sound_to_play(&game.sounds, sound_kind) {
                    continue;
                }

                play_track(
                    game.sounds
                        .get(calculate_index_of_sound_kind(sound_kind))
                        .and_then(|sound| sound.track.as_ref()),
                    game.sound_paddle_hit.as_ref(),
                );
            }
            tick_deadline += tick_ns;
            ticks_run_in_frame += 1;
            if game.quit_requested {
                break;
            }
        }

        if ticks_run_in_frame > 0 {
            commands_waiting_for_tick.clear();
        }

        if ticks_ns_tick_start + frame_ns / 2 >= tick_deadline {
            tick_deadline = ticks_ns_tick_start + tick_ns;
        }

        if game.quit_requested {
            break;
        }

        let ticks_ns_since_tick_due = i64::try_from(read_ticks_ns(clock)).unwrap_or(i64::MAX)
            - i64::try_from(tick_deadline).unwrap_or(i64::MAX)
            + i64::try_from(tick_ns).unwrap_or(i64::MAX)
            + i64::try_from(frame_ns / 2).unwrap_or(i64::MAX);
        let alpha = (ticks_ns_since_tick_due as f32 / tick_ns as f32).clamp(0.0, 1.0);
        let ticks_ns_render_start = read_ticks_ns(clock);
        if !game.window_minimized {
            let projection_size = game.render_configuration.projection_size;
            let camera = game.camera;
            let camera_of_the_view =
                build_frame_of_debug_interface(&mut game, camera, projection_size);

            let previous_tick = game.renderer.previous_tick;
            draw(
                &mut game.renderer,
                camera_of_the_view,
                game.current_scene.as_ref(),
                game.level,
                game.wins,
                game.settings.wins_per_level,
                game.status,
                &game.render_configuration,
                &game.render_configuration.font_page.glyphs,
                (read_ticks_ns(clock) / 1_000_000) as f32 / MILLISECONDS_PER_SECOND as f32,
                previous_tick,
                alpha,
                &mut game.debug_info,
            );
        }

        if cfg!(debug_assertions) {
            store_durations_of_frame(
                &mut game.debug_info.frame_statistics,
                ticks_ns_tick_start,
                ticks_ns_render_start,
                read_ticks_ns(clock),
            );
        }

        let ticks_ns_frame_end = read_ticks_ns(clock);
        if ticks_ns_frame_end < frame_deadline {
            std::thread::sleep(Duration::from_nanos(frame_deadline - ticks_ns_frame_end));
        }

        frame_deadline += frame_ns;
        if ticks_ns_frame_end > frame_deadline {
            frame_deadline = ticks_ns_frame_end + frame_ns;
        }
    }

    if game.mixer.is_none() {
        tracing::debug!("pong | the audio has not started, so no audio stops");
    } else {
        tracing::debug!("pong | the audio has stopped");
    }

    if game.debug_info.ui_started {
        tracing::debug!("pong | the debug interface has stopped");
    }

    tracing::debug!("pong | the game has stopped");
    stop_logging();

    ExitCode::SUCCESS
}

/// Gives the game the settings it starts with, the camera, the progress of the first level, and
/// no scene.
pub(crate) fn setup_game(game: &mut GameInfo<'_>, game_settings: GameSettings) {
    game.settings = game_settings;
    game.camera = Camera2D::new(IVec2::new(0, 0), 1.0);
    game.status = GameStatusKind::Playing;
    game.goals_ai = 0;
    game.goals_player = 0;
    game.scorer = ScorerKind::None;
    game.level = game_settings.level_at_start;
    game.wins = 0;
    game.quit_requested = false;
    for sound in &mut game.sounds {
        sound.to_play = false;
    }
    game.current_scene = None;
}

/// Draws the scene of the game under a camera, between the last tick and this one by alpha.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the debug interface it draws"
)]
pub(crate) fn draw(
    renderer: &mut Renderer,
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
    level: i32,
    wins: i32,
    wins_per_level: i32,
    status: GameStatusKind,
    render_configuration: &RenderConfiguration<'_>,
    glyphs_text: &[Glyph],
    seconds: f32,
    previous_tick: PreviousTick,
    alpha: f32,
    debug_info: &mut DebugInfo,
) {
    let previous_tick_of_scene = (previous_tick.scene_kind
        == determine_scene_of_tick_based_on_scene(scene_kind)
        && (previous_tick.status == GameStatusKind::Lost) == (status == GameStatusKind::Lost))
        .then_some(previous_tick);

    clear_lists_of_renderer(
        &mut renderer.world.sprites,
        &mut renderer.world.sprites_bloomed,
        &mut renderer.world.waves,
        &mut renderer.world.sprites_pipeline,
        &mut renderer.ui.glyphs,
        &mut renderer.post.frames,
    );

    let gpu_device = render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game);
    let line_height = render_configuration.font_page.line_height;
    match scene_kind {
        None => {}
        Some(SceneKind::Startup(scene_state)) => {
            scene_startup_draw(
                renderer,
                scene_state.menu_choice,
                scene_state.collapse_ticks,
                previous_tick_of_scene,
                alpha,
                &render_configuration.menu_texts,
                render_configuration.menu_title_y,
                render_configuration.menu_item_spacing,
                line_height,
                render_configuration.projection_size,
                glyphs_text,
            );
            scene_startup_render_frame(
                renderer,
                gpu_device,
                render_configuration.surface.as_ref(),
                render_configuration.projection,
                camera,
                seconds,
                debug_info,
            );
        }
        Some(SceneKind::Game(scene_state)) => {
            scene_game_draw(
                renderer,
                scene_state,
                previous_tick_of_scene,
                alpha,
                level,
                wins,
                wins_per_level,
                status,
                camera,
                render_configuration.projection_size,
                &render_configuration.menu_texts,
                render_configuration.menu_title_y,
                render_configuration.menu_item_spacing,
                line_height,
                glyphs_text,
            );
            scene_game_render_frame(
                renderer,
                gpu_device,
                render_configuration.surface.as_ref(),
                render_configuration.projection,
                camera,
                seconds,
                debug_info,
            );
        }
    }
}

/// Fills the commands of a tick with the waiting commands that belong to it.
pub(crate) fn fill_commands_of_tick(
    commands_of_tick: &mut VecDeque<InputCommand>,
    commands_waiting_for_tick: &VecDeque<InputCommand>,
    index_first_command_of_frame: usize,
    first_tick_of_frame: bool,
) {
    for (index, command) in commands_waiting_for_tick.iter().enumerate() {
        if is_command_of_tick(
            *command,
            index,
            index_first_command_of_frame,
            first_tick_of_frame,
        ) {
            commands_of_tick.push_back(*command);
        }
    }
}

/// Pumps the events of the window and turns them and the keys that are held into the commands
/// of the frame: passes every event on to the debug interface first, fits the frame textures to
/// a new size of the window, and finds the menu item under the pointer.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the event loop, the events and the held keys winit hands over"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the input of a frame is read in one place, as the Odin procedure does"
)]
pub(crate) fn get_input_from_player(
    input: &mut Input,
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    input_devices: &mut InputDevices,
    renderer: &mut Renderer,
    gpu_device: Option<&Gpu>,
    surface: Option<&mut SurfaceOfWindow>,
    window: Option<&Window>,
    debug_info: &mut DebugInfo,
    debug_enabled: bool,
    window_size: &mut IVec2,
    window_pixel_size: &mut IVec2,
    window_minimized: &mut bool,
    projection_size: IVec2,
    menu_texts: &[&'static str; 2],
    line_height: f32,
    menu_title_y: f32,
    menu_item_spacing: f32,
    glyphs_text: &[Glyph],
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
) {
    input.commands.clear();

    if !pump_events_of_window(event_loop, window_events) {
        input.commands.push_back(InputCommand::RequestCloseWindow);
    }
    *window_minimized = window.and_then(Window::is_minimized).unwrap_or(false);

    let mut window_resized = false;
    let mut clicked = false;
    let mut wheel_notches: f32 = 0.0;
    for event in window_events.events.drain(..) {
        if let WindowEvent::KeyboardInput {
            event: key_event,
            is_synthetic: true,
            ..
        } = &event
            && key_event.state == ElementState::Pressed
        {
            continue;
        }

        let input_event = convert_window_event_to_input_event(&event);
        if let Some(input_event) = input_event {
            update_input_devices_with_event(input_devices, input_event);
            if process_event_of_debug_interface(debug_info, debug_enabled, input_event) {
                continue;
            }
        }

        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other events give no command"
        )]
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                input.commands.push_back(InputCommand::RequestCloseWindow);
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                window_resized = true;
            }
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                if key_event.state != ElementState::Pressed || key_event.repeat {
                    continue;
                }

                let PhysicalKey::Code(key) = key_event.physical_key else {
                    continue;
                };

                append_commands_of_key_down(&mut input.commands, key);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => clicked = true,
            WindowEvent::MouseWheel { .. } => {
                if let Some(InputEvent::MouseWheel { notches }) = input_event {
                    wheel_notches += notches;
                }
            }
            _ => {}
        }
    }

    let size_of_the_window = window.map_or(IVec2::ZERO, |window| {
        let size = window.inner_size();
        IVec2::new(
            i32::try_from(size.width).unwrap_or(0),
            i32::try_from(size.height).unwrap_or(0),
        )
    });

    if debug_enabled {
        let index_first_debug_command = input.commands.len();
        if debug_info.collisions_toggle_clicked {
            input
                .commands
                .push_back(InputCommand::DebugToggleCollisionsOnOff);
            debug_info.collisions_toggle_clicked = false;
        }

        let mouse = input_devices.mouse_of_the_debug_interface;
        let mut wheel_notches_of_the_view = 0.0;
        let mut drag = Vec2::ZERO;
        let mut pointer_of_debug_view = projection_size.as_vec2() / 2.0;
        let mouse_taken_by_the_interface = debug_info
            .interface
            .as_ref()
            .is_some_and(|interface| interface.context.egui_wants_pointer_input());
        if !mouse_taken_by_the_interface
            && mouse.size_of_the_window.x > 0
            && mouse.size_of_the_window.y > 0
        {
            let scale_to_projection =
                projection_size.as_vec2() / mouse.size_of_the_window.as_vec2();
            if mouse.left_button_held {
                drag = mouse.moved_by * scale_to_projection;
            }

            if let Some(pointer) = mouse.pointer
                && pointer.x >= 0.0
                && pointer.y >= 0.0
            {
                pointer_of_debug_view = pointer * scale_to_projection;
            }

            wheel_notches_of_the_view = mouse.wheel_notches;
            if drag != Vec2::ZERO {
                input.commands.push_back(InputCommand::DebugMouseDrag);
            }

            if wheel_notches_of_the_view > 0.0 {
                input.commands.push_back(InputCommand::DebugMouseZoomIn);
            } else if wheel_notches_of_the_view < 0.0 {
                input.commands.push_back(InputCommand::DebugMouseZoomOut);
            }
        }

        let debug_commands: Vec<InputCommand> = input
            .commands
            .iter()
            .skip(index_first_debug_command)
            .copied()
            .collect();
        for command in debug_commands {
            process_command_of_debug_view(
                debug_info,
                command,
                wheel_notches_of_the_view,
                drag,
                pointer_of_debug_view,
            );
        }
    }

    if debug_info.ui_started {
        start_frame_of_mouse_of_debug_interface(input_devices, wheel_notches, size_of_the_window);
    }

    if is_one_of_keys_held(&input_devices.keys_held, &SCANCODES_UP) {
        input.commands.push_back(InputCommand::KeyMoveUp);
    }

    if is_one_of_keys_held(&input_devices.keys_held, &SCANCODES_DOWN) {
        input.commands.push_back(InputCommand::KeyMoveDown);
    }

    *window_size = size_of_the_window;
    if size_of_the_window.x > 0 && size_of_the_window.y > 0 {
        *window_pixel_size = size_of_the_window;
        if window_resized {
            input.commands.push_back(InputCommand::WindowResized);
            if let Some(gpu_device) = gpu_device {
                if let Some(surface_of_the_window) = surface {
                    configure_surface_of_window(
                        gpu_device,
                        surface_of_the_window,
                        *window_pixel_size,
                    );
                }

                let _textures_fit = try_fit_frame_textures_to_size(
                    &mut renderer.world.target,
                    &mut renderer.output_texture,
                    &mut renderer.frame_size,
                    gpu_device,
                    *window_pixel_size,
                );
            }
        }
    } else {
        *window_pixel_size = IVec2::ZERO;
    }

    let Some(pointer) = input_devices.pointer.filter(|_| !debug_enabled) else {
        return;
    };

    add_commands_of_pointer_on_menu(
        &mut input.commands,
        pointer,
        clicked,
        *window_size,
        projection_size,
        menu_texts,
        line_height,
        menu_title_y,
        menu_item_spacing,
        glyphs_text,
        camera,
        scene_kind,
    );
}

/// Adds the commands of a key that is pressed down: the up, down and choose keys of the menus,
/// escape asks to quit, P pauses or goes on and F12 shows or hides the debug interface.
pub(crate) fn append_commands_of_key_down(commands: &mut VecDeque<InputCommand>, key: KeyCode) {
    if SCANCODES_UP.contains(&key) {
        commands.push_back(InputCommand::KeySelectUp);
    }

    if SCANCODES_DOWN.contains(&key) {
        commands.push_back(InputCommand::KeySelectDown);
    }

    const SCANCODES_CHOOSE: [KeyCode; 3] = [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space];
    if SCANCODES_CHOOSE.contains(&key) {
        commands.push_back(InputCommand::KeyChoose);
    }

    if key == KeyCode::Escape {
        commands.push_back(InputCommand::QuitRequested);
    } else if key == KeyCode::KeyP {
        commands.push_back(InputCommand::RequestPauseOnOff);
    } else if key == KeyCode::F12 {
        commands.push_back(InputCommand::RequestDebugOnOff);
    }
}

/// Adds the commands of the pointer to the commands of a frame: the menu item of the scene under
/// the pointer is pointed at, and also chosen when the left mouse button was clicked. A pointer
/// outside the menu items, a window without a size or a game without a scene adds nothing.
#[expect(
    clippy::too_many_arguments,
    reason = "the pointer part of the Odin procedure that reads the input, with the parameters it reads"
)]
pub(crate) fn add_commands_of_pointer_on_menu(
    commands: &mut VecDeque<InputCommand>,
    pointer: Vec2,
    clicked: bool,
    window_size: IVec2,
    projection_size: IVec2,
    menu_texts: &[&'static str; 2],
    line_height: f32,
    menu_title_y: f32,
    menu_item_spacing: f32,
    glyphs_text: &[Glyph],
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
) {
    if window_size.x <= 0 || window_size.y <= 0 {
        return;
    }

    let scale = projection_size.as_vec2() / window_size.as_vec2();
    let pointer_in_projection = (pointer.as_ivec2().as_vec2() * scale).as_ivec2().as_vec2();
    let places_menu_choices = calculate_places_of_menu_choices(
        menu_texts,
        glyphs_text,
        line_height,
        projection_size,
        menu_title_y,
        menu_item_spacing,
    );
    let mut menu_choice_found = None;
    for menu_choice_kind in MENU_CHOICE_KINDS {
        let place_on_screen = calculate_place_on_screen(
            *read_menu_choice(&places_menu_choices, menu_choice_kind),
            camera,
        );
        if pointer_in_projection.x >= place_on_screen.x
            && pointer_in_projection.x <= place_on_screen.x + place_on_screen.w
            && pointer_in_projection.y >= place_on_screen.y
            && pointer_in_projection.y <= place_on_screen.y + place_on_screen.h
        {
            menu_choice_found = Some(menu_choice_kind);
        }
    }

    let Some(menu_choice_pointed) = menu_choice_found else {
        return;
    };

    let (command_pointed, command_selected) = match (scene_kind, menu_choice_pointed) {
        (Some(SceneKind::Startup(_)), MenuChoiceKind::StartGame) => (
            InputCommand::SceneStartupStartGamePointed,
            InputCommand::SceneStartupStartGameSelected,
        ),
        (Some(SceneKind::Startup(_)), MenuChoiceKind::QuitGame) => (
            InputCommand::SceneStartupQuitGamePointed,
            InputCommand::SceneStartupQuitGameSelected,
        ),
        (Some(SceneKind::Game(_)), MenuChoiceKind::StartGame) => (
            InputCommand::SceneGameStartGamePointed,
            InputCommand::SceneGameStartGameSelected,
        ),
        (Some(SceneKind::Game(_)), MenuChoiceKind::QuitGame) => (
            InputCommand::SceneGameQuitGamePointed,
            InputCommand::SceneGameQuitGameSelected,
        ),
        (None, MenuChoiceKind::StartGame | MenuChoiceKind::QuitGame) => return,
    };

    commands.push_back(command_pointed);
    if clicked {
        commands.push_back(command_selected);
    }
}

/// Returns whether a waiting command belongs to a tick: held keys belong to the first tick of a
/// frame and to the ticks of their own frame, pointers to the ticks of their own frame, and
/// presses only to the first tick of a frame.
#[must_use]
pub(crate) const fn is_command_of_tick(
    command: InputCommand,
    index_command: usize,
    index_first_command_of_frame: usize,
    first_tick_of_frame: bool,
) -> bool {
    let command_of_the_frame = index_command >= index_first_command_of_frame;
    match command {
        InputCommand::KeyMoveUp | InputCommand::KeyMoveDown => {
            first_tick_of_frame || command_of_the_frame
        }
        InputCommand::SceneStartupStartGamePointed
        | InputCommand::SceneStartupQuitGamePointed
        | InputCommand::SceneGameStartGamePointed
        | InputCommand::SceneGameQuitGamePointed => command_of_the_frame,
        InputCommand::KeySelectUp
        | InputCommand::KeySelectDown
        | InputCommand::KeyChoose
        | InputCommand::RequestPauseOnOff
        | InputCommand::QuitRequested
        | InputCommand::SceneStartupStartGameSelected
        | InputCommand::SceneStartupQuitGameSelected
        | InputCommand::SceneGameStartGameSelected
        | InputCommand::SceneGameQuitGameSelected => first_tick_of_frame,
        InputCommand::RequestDebugOnOff
        | InputCommand::DebugToggleCollisionsOnOff
        | InputCommand::DebugMouseDrag
        | InputCommand::DebugMouseZoomIn
        | InputCommand::DebugMouseZoomOut
        | InputCommand::RequestCloseWindow
        | InputCommand::WindowResized => false,
    }
}

/// Returns whether one of the keys is held.
#[must_use]
pub(crate) fn is_one_of_keys_held(keyboard: &[KeyCode], scancodes: &[KeyCode]) -> bool {
    scancodes.iter().any(|scancode| keyboard.contains(scancode))
}

/// Loads the sound of a paddle hit from the pack and creates its track on the mixer for every
/// sound kind, panned to the side of its paddle.
pub(crate) fn load_sound_paddle_hit(
    asset_pack: &Pack,
    mixer: &rodio::MixerDeviceSink,
    sound_paddle_hit: &mut Option<SoundOfPack>,
    sounds: &mut [SoundOfKind; SOUND_KIND_COUNT],
) {
    const SOUND_PADDLE_HIT_FILE: &str = "audio/paddle_hit.wav";
    let Some(bytes_sound) = find_asset_in_pack(asset_pack, SOUND_PADDLE_HIT_FILE) else {
        tracing::warn!(
            "pong | the sound {SOUND_PADDLE_HIT_FILE} is not in the pack, so it is not loaded"
        );
        return;
    };

    let count_bytes_sound = bytes_sound.len();
    let sound_loaded = match rodio::Decoder::new(Cursor::new(bytes_sound)) {
        Ok(decoder) => decoder.buffered(),
        Err(decoder_error) => {
            tracing::warn!(
                "pong | the sound {SOUND_PADDLE_HIT_FILE} could not be created from memory: {decoder_error}"
            );
            return;
        }
    };

    *sound_paddle_hit = Some(sound_loaded);
    tracing::debug!(
        "pong | the sound {SOUND_PADDLE_HIT_FILE} of {count_bytes_sound} bytes is loaded from memory"
    );

    for sound_kind in SOUND_KINDS {
        let gains = match sound_kind {
            SoundKind::PaddleHitAi => [0.0, 1.0],
            SoundKind::PaddleHitPlayer => [1.0, 0.0],
        };
        if let Some(sound) = sounds.get_mut(calculate_index_of_sound_kind(sound_kind)) {
            sound.track = Some(Track {
                player: rodio::Player::connect_new(mixer.mixer()),
                gains,
            });
        }
    }
}

/// Returns the places of the scene of the last tick, to draw between the ticks.
#[must_use]
pub(crate) fn read_previous_tick_of_game(
    scene_kind: Option<&SceneKind>,
    status: GameStatusKind,
) -> PreviousTick {
    let mut result = PreviousTick {
        scene_kind: determine_scene_of_tick_based_on_scene(scene_kind),
        status,
        ..PreviousTick::default()
    };

    match scene_kind {
        None => {}
        Some(SceneKind::Startup(scene_state)) => {
            result.collapse_ticks = scene_state.collapse_ticks;
        }
        Some(SceneKind::Game(scene_state)) => {
            let world_state = &scene_state.world_state;
            result.player_paddle_position = IVec2::new(
                world_state.player_paddle.collider.x,
                world_state.player_paddle.collider.y,
            );
            result.ai_paddle_position = IVec2::new(
                world_state.ai_paddle.collider.x,
                world_state.ai_paddle.collider.y,
            );
            result.ball_position =
                world_state.ball.collider.center - world_state.ball.collider.radius;
            result.collapse_ticks = scene_state.collapse_ticks;
        }
    }

    result
}

/// Opens the audio device.
///
/// Returns `None` when there is no audio device, and the game then runs without sound.
#[must_use]
pub(crate) fn start_audio() -> Option<rodio::MixerDeviceSink> {
    let mut result = match rodio::DeviceSinkBuilder::open_default_sink() {
        Ok(mixer) => mixer,
        Err(device_error) => {
            tracing::warn!(
                "pong | the audio device could not be started, the game runs without sound: {device_error}"
            );
            return None;
        }
    };
    result.log_on_drop(false);

    tracing::debug!("pong | the audio has started");

    Some(result)
}

/// Opens the audio device and loads the sound of a paddle hit.
pub(crate) fn start_audio_and_load_sound(
    asset_pack: &Pack,
    mixer: &mut Option<rodio::MixerDeviceSink>,
    sound_paddle_hit: &mut Option<SoundOfPack>,
    sounds: &mut [SoundOfKind; SOUND_KIND_COUNT],
) {
    if let Some(mixer_started) = start_audio() {
        load_sound_paddle_hit(asset_pack, &mixer_started, sound_paddle_hit, sounds);
        *mixer = Some(mixer_started);
    }

    tracing::debug!("pong | the game started");
}

/// Starts the log, loads the pack the program carries, sets up the graphics where the game draws,
/// gives the game its settings and switches to the startup scene.
///
/// Returns the pack, which the set-up after it loads the sound from, or `None` when the game is
/// not set up.
#[must_use]
pub(crate) fn try_initialize<'gpu>(
    game: &mut GameInfo<'gpu>,
    title_log: &str,
    graphics_kind: GraphicsKind<'_, 'gpu>,
) -> Option<Pack> {
    start_logging(title_log, GAME_VERSION);

    const BYTES_OF_THE_PACK: &[u8] = include_bytes!("../assets/pong.fen_pack");
    let Some(result) = load_pack_from_bytes(BYTES_OF_THE_PACK.to_vec()) else {
        tracing::error!("pong | the pack the program carries is no pack of this version");
        return None;
    };

    game.render_configuration = describe_render_configuration();
    game.renderer = Renderer::new(
        WorldPass::new(
            None,
            SpritesPipeline::default(),
            None,
            WavePipeline::default(),
            None,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "pong world sprites"),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "pong world sprites bloomed"),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "pong world waves"),
            FColor::new(0.10, 0.10, 0.11, 1.0),
            FColor::new(1.0, 1.0, 1.0, 0.55),
            FColor::new(1.0, 0.85, 0.35, 1.0),
        ),
        UiPass::new(
            None,
            UiPipeline::default(),
            Vec::new(),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "pong ui glyphs"),
            GAME_TITLE,
            FColor::new(1.0, 1.0, 1.0, 1.0),
            FColor::new(1.0, 1.0, 1.0, 0.45),
            24.0,
            "level %d   wins %d of %d",
            "you lose",
        ),
        PostPass::new(
            None,
            OldTvPipeline::default(),
            Vec::new(),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "pong post frames"),
            FColor::new(0.0, 0.0, 0.0, 0.0),
            0.7,
        ),
        None,
        None,
        None,
        None,
        IVec2::ZERO,
        PreviousTick::default(),
    );
    if !try_set_up_graphics(
        &mut game.render_configuration,
        &mut game.renderer,
        &result,
        graphics_kind,
    ) {
        return None;
    }

    setup_game(game, SETTINGS_AT_START);

    tracing::debug!("pong | starting the game");

    switch_world_to_scene_startup(&mut game.current_scene);

    Some(result)
}

/// Runs a tick of the scene of the game with the commands of the tick, and switches the scene
/// when it asks for it.
pub(crate) fn update(game: &mut GameInfo<'_>, commands: &VecDeque<InputCommand>) {
    for sound in &mut game.sounds {
        sound.to_play = false;
    }
    game.quit_requested = false;

    match game.current_scene.take() {
        None => {}
        Some(SceneKind::Startup(mut scene_state)) => {
            let result = scene_startup_update(&mut scene_state, commands);
            game.current_scene = Some(SceneKind::Startup(scene_state));
            match result.request {
                SceneRequestKind::None => {}
                SceneRequestKind::NewGame => start_a_new_game_from_first_level(game),
                SceneRequestKind::Quit => game.quit_requested = true,
            }
        }
        Some(SceneKind::Game(mut scene_state)) => {
            let game_settings = game.settings;
            let result = scene_game_update(&mut scene_state, commands, game, &game_settings);
            game.current_scene = Some(SceneKind::Game(scene_state));
            match result.request {
                SceneRequestKind::None => {}
                SceneRequestKind::NewGame => {
                    start_a_new_game_from_first_level(game);
                    return;
                }
                SceneRequestKind::Quit => game.quit_requested = true,
            }

            for (sound, to_play) in game.sounds.iter_mut().zip(result.sounds_to_play) {
                sound.to_play = to_play;
            }
        }
    }
}

/// Returns the input event of a window event: a key, a mouse button, a pointer move, the pointer
/// leaving the window or a turn of the wheel in notches. Returns `None` for other events and for
/// keys without a key code.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a pointer in the window and a turn of the wheel are small numbers that f32 holds"
)]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the other events of the window are not read by the debug interface or the held keys"
)]
#[must_use]
fn convert_window_event_to_input_event(event: &WindowEvent) -> Option<InputEvent> {
    match event {
        WindowEvent::KeyboardInput {
            event: key_event, ..
        } => {
            let PhysicalKey::Code(key) = key_event.physical_key else {
                return None;
            };
            match key_event.state {
                ElementState::Pressed => Some(InputEvent::KeyDown {
                    key,
                    repeat: key_event.repeat,
                }),
                ElementState::Released => Some(InputEvent::KeyUp { key }),
            }
        }
        WindowEvent::MouseInput { state, button, .. } => {
            let button = if *button == MouseButton::Left {
                MouseButtonKind::Left
            } else {
                MouseButtonKind::Other
            };
            match state {
                ElementState::Pressed => Some(InputEvent::MouseButtonDown { button }),
                ElementState::Released => Some(InputEvent::MouseButtonUp { button }),
            }
        }
        WindowEvent::CursorMoved { position, .. } => Some(InputEvent::PointerMoved {
            position: Vec2::new(position.x as f32, position.y as f32),
        }),
        WindowEvent::CursorLeft { .. } => Some(InputEvent::PointerLeft),
        WindowEvent::MouseWheel { delta, .. } => {
            const WHEEL_PIXELS_PER_NOTCH: f32 = 120.0;
            let notches = match delta {
                MouseScrollDelta::LineDelta(_, lines) => *lines,
                MouseScrollDelta::PixelDelta(pixels) => pixels.y as f32 / WHEEL_PIXELS_PER_NOTCH,
            };
            Some(InputEvent::MouseWheel { notches })
        }
        _ => None,
    }
}

/// Plays the sound of a paddle hit on a track with the gains of the track, after it stops what the
/// track was playing. Does nothing when the track or the sound is missing.
fn play_track(track: Option<&Track>, sound_paddle_hit: Option<&SoundOfPack>) {
    let (Some(track), Some(sound_paddle_hit)) = (track, sound_paddle_hit) else {
        return;
    };

    track.player.clear();
    track.player.append(rodio::source::ChannelVolume::new(
        sound_paddle_hit.clone(),
        track.gains.to_vec(),
    ));
    track.player.play();
}

/// Returns the nanoseconds since the clock started.
#[must_use]
fn read_ticks_ns(clock: Instant) -> u64 {
    u64::try_from(clock.elapsed().as_nanos()).unwrap_or(u64::MAX)
}
