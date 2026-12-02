//! Asteroid syndicate: a main menu and a play scene with a small asteroid in the middle of the
//! field, drawn with an analog tv look.

mod atlas_generated;
mod atlas_sprites_generated;
mod core_console_logging;
mod core_entities;
mod core_game_info;
mod core_game_settings;
mod core_graphics;
mod core_input;
mod core_rendering;
mod core_scenes;
mod effect_analog;
mod scene_main_menu;
mod scene_play;
mod shaders;

#[cfg(test)]
mod test_helper;

use std::collections::VecDeque;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use fenrir_utils::asset_management::load_pack_from_bytes;
use fenrir_utils::graphics::{Gpu, create_instance_buffer};
use fenrir_utils::physics::{
    FRAMES_PER_SECOND, MILLISECONDS_PER_SECOND, NANOSECONDS_PER_SECOND, TICKS_PER_SECOND,
};
use fenrir_utils::types::Camera2D;
use glam::{IVec2, Vec2};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::EventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::Window;

use crate::atlas_sprites_generated::FRAME_OF_ASTEROID_SMALL_0;
use crate::core_console_logging::{start_logging, stop_logging};
use crate::core_game_info::GameInfo;
use crate::core_game_settings::{GameSettings, SETTINGS_AT_START};
use crate::core_graphics::{
    AnalogPass, AnalogPipeline, Glyph, Renderer, SpritePipeline, SurfaceOfWindow, UiPass,
    WorldPass, read_gpu_of_game, read_layer_size_of_atlases,
};
use crate::core_input::{Input, InputCommand, WindowEvents, pump_events_of_window};
use crate::core_rendering::{
    GraphicsKind, calculate_place_on_screen, clear_lists_of_renderer, configure_surface_of_window,
    describe_render_configuration, try_fit_frame_textures_to_size, try_set_up_graphics,
};
use crate::core_scenes::SceneKind;
use crate::effect_analog::AnalogEffect;
use crate::scene_main_menu::{
    SceneMainMenuRequestKind, calculate_place_of_start_scene_main_menu, scene_main_menu_draw,
    scene_main_menu_render_frame, scene_main_menu_update,
};
use crate::scene_play::{
    create_scene_play_state, scene_play_draw, scene_play_render_frame, scene_play_update,
};

/// The title of the game, which the window and the log carry.
pub(crate) const GAME_TITLE: &str = "asteroid_syndicate";
/// The version of the game.
pub(crate) const GAME_VERSION: &str = "0.1";

#[expect(
    clippy::too_many_lines,
    reason = "the loop of the game stays in main, as in the Odin code"
)]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the milliseconds of a game keep enough precision in f32"
)]
fn main() -> ExitCode {
    let clock = Instant::now();
    let mut game = GameInfo::new(describe_render_configuration());
    let mut window_events = WindowEvents::default();

    let mut event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(event_loop_error) => {
            start_logging(GAME_TITLE, GAME_VERSION);
            tracing::error!("asteroid_syndicate | winit could not be started: {event_loop_error}");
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
        tracing::error!("asteroid_syndicate | the game could not be set up");
        stop_logging();
        return ExitCode::FAILURE;
    }

    tracing::debug!("asteroid_syndicate | the game started");

    let frame_ns =
        NANOSECONDS_PER_SECOND.unsigned_abs() / u64::from(FRAMES_PER_SECOND.unsigned_abs());
    let tick_ns =
        NANOSECONDS_PER_SECOND.unsigned_abs() / u64::from(TICKS_PER_SECOND.unsigned_abs());
    let ticks_ns_loop_start = read_ticks_ns(clock);
    let mut frame_deadline = ticks_ns_loop_start + frame_ns;
    let mut tick_deadline = ticks_ns_loop_start;

    let mut frame_input = Input::new(VecDeque::new());
    let mut commands_tick = VecDeque::new();

    loop {
        get_input_from_player(
            &mut frame_input,
            &mut event_loop,
            &mut window_events,
            &mut game.renderer.world.target,
            &mut game.renderer.output_texture,
            &mut game.renderer.frame_size,
            &mut game.window_size,
            &mut game.window_pixel_size,
            &mut game.window_minimized,
            game.render_configuration
                .gpu_device
                .as_ref()
                .map(read_gpu_of_game),
            game.render_configuration.surface.as_mut(),
            game.render_configuration.window.as_deref(),
            game.render_configuration.projection_size,
            &game.render_configuration.font_page.glyphs,
            game.render_configuration.font_page.line_height,
            game.camera,
            game.current_scene.as_ref(),
        );

        if frame_input
            .commands
            .contains(&InputCommand::RequestCloseWindow)
        {
            break;
        }

        append_commands_of_frame_to_tick(&mut commands_tick, &frame_input.commands);

        let ticks_ns_tick_start = read_ticks_ns(clock);
        let mut ticks_run_in_frame = 0;

        const TICKS_CAUGHT_UP_PER_FRAME_MAX: i32 = 4;
        while ticks_run_in_frame < TICKS_CAUGHT_UP_PER_FRAME_MAX
            && ticks_ns_tick_start + frame_ns / 2 >= tick_deadline
        {
            update(&mut game, &commands_tick);
            commands_tick.clear();
            tick_deadline += tick_ns;
            ticks_run_in_frame += 1;
            if game.quit_requested {
                break;
            }
        }

        if ticks_ns_tick_start + frame_ns / 2 >= tick_deadline {
            tick_deadline = ticks_ns_tick_start + tick_ns;
        }

        if game.quit_requested {
            break;
        }

        if !game.window_minimized {
            draw(
                &mut game,
                (read_ticks_ns(clock) / 1_000_000) as f32 / MILLISECONDS_PER_SECOND as f32,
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

    tracing::debug!("asteroid_syndicate | the game has stopped");
    stop_logging();

    ExitCode::SUCCESS
}

/// Gives the game the settings it starts with, the camera, and no pause, quit or scene.
pub(crate) fn setup_game(game: &mut GameInfo<'_>, game_settings: GameSettings) {
    game.settings = game_settings;
    game.camera = Camera2D::new(IVec2::new(0, 0), 1.0);
    game.quit_requested = false;
    game.paused = false;
    game.current_scene = None;
}

/// Adds the commands of a frame that the ticks run on to the commands of the next tick.
pub(crate) fn append_commands_of_frame_to_tick(
    commands_tick: &mut VecDeque<InputCommand>,
    commands_frame: &VecDeque<InputCommand>,
) {
    for command in commands_frame {
        match command {
            InputCommand::KeyChoose
            | InputCommand::KeyBack
            | InputCommand::RequestPauseOnOff
            | InputCommand::SceneMainMenuStartPointed
            | InputCommand::SceneMainMenuStartSelected => commands_tick.push_back(*command),
            InputCommand::RequestCloseWindow | InputCommand::WindowResized => {}
        }
    }
}

/// Draws the scene of the game.
pub(crate) fn draw(game: &mut GameInfo<'_>, seconds: f32) {
    clear_lists_of_renderer(
        &mut game.renderer.world.sprites,
        &mut game.renderer.ui.glyphs,
    );

    let camera = game.camera;
    let render_configuration = &game.render_configuration;
    let gpu_device = render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game);
    let font_page = &render_configuration.font_page;
    match &game.current_scene {
        None => {}
        Some(SceneKind::MainMenu) => {
            scene_main_menu_draw(
                &mut game.renderer.ui.glyphs,
                read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
                &font_page.glyphs,
                font_page.line_height,
                render_configuration.projection_size,
            );
            scene_main_menu_render_frame(
                &mut game.renderer,
                gpu_device,
                render_configuration.surface.as_ref(),
                render_configuration.frame_clear_color,
                render_configuration.projection,
                camera,
            );
        }
        Some(SceneKind::Play(scene_state)) => {
            scene_play_draw(
                &mut game.renderer.world.sprites,
                read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
                scene_state.world_state.asteroid_small.collider,
                FRAME_OF_ASTEROID_SMALL_0,
                camera,
                render_configuration.projection_size,
            );
            scene_play_render_frame(
                &mut game.renderer,
                gpu_device,
                render_configuration.surface.as_ref(),
                render_configuration.frame_clear_color,
                render_configuration.projection,
                camera,
                seconds,
            );
        }
    }
}

/// Pumps the events of the window and turns them into the commands of the frame: fits the frame
/// textures to a new size of the window, and finds whether the pointer is on start in the main
/// menu.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the event loop, the events and the surface winit and wgpu hand over"
)]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a pointer in the window is a small number that f32 and i32 hold"
)]
pub(crate) fn get_input_from_player(
    input: &mut Input,
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    frame_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    window_size: &mut IVec2,
    window_pixel_size: &mut IVec2,
    window_minimized: &mut bool,
    gpu_device: Option<&Gpu>,
    surface: Option<&mut SurfaceOfWindow>,
    window: Option<&Window>,
    projection_size: IVec2,
    glyphs: &[Glyph],
    line_height: f32,
    camera: Camera2D,
    current_scene: Option<&SceneKind>,
) {
    input.commands.clear();

    *window_pixel_size = IVec2::new(0, 0);

    if !pump_events_of_window(event_loop, window_events) {
        input.commands.push_back(InputCommand::RequestCloseWindow);
    }
    *window_minimized = window.and_then(Window::is_minimized).unwrap_or(false);

    let mut window_resized = false;
    let mut clicked = false;
    for event in window_events.events.drain(..) {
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
                event: key_event,
                is_synthetic,
                ..
            } => {
                if is_synthetic || key_event.state != ElementState::Pressed || key_event.repeat {
                    continue;
                }

                let PhysicalKey::Code(key) = key_event.physical_key else {
                    continue;
                };

                append_commands_of_key_down(&mut input.commands, key, current_scene);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => clicked = true,
            WindowEvent::CursorMoved { position, .. } => {
                window_events.pointer = Some(Vec2::new(position.x as f32, position.y as f32));
            }
            WindowEvent::CursorLeft { .. } => window_events.pointer = None,
            _ => {}
        }
    }

    *window_size = window.map_or(IVec2::new(0, 0), |window| {
        let size = window.inner_size();
        IVec2::new(
            i32::try_from(size.width).unwrap_or(0),
            i32::try_from(size.height).unwrap_or(0),
        )
    });

    let window_pixel_size_read = *window_size;
    if window_pixel_size_read.x > 0 && window_pixel_size_read.y > 0 {
        *window_pixel_size = window_pixel_size_read;
        if window_resized {
            input.commands.push_back(InputCommand::WindowResized);
        }
    }

    let pointer = window_events.pointer.map(|pointer_in_window| {
        IVec2::new(pointer_in_window.x as i32, pointer_in_window.y as i32)
    });

    if input.commands.contains(&InputCommand::WindowResized)
        && let Some(gpu_device) = gpu_device
    {
        if let Some(surface_of_the_window) = surface {
            configure_surface_of_window(gpu_device, surface_of_the_window, *window_pixel_size);
        }

        let _textures_fit = try_fit_frame_textures_to_size(
            frame_target,
            output_texture,
            frame_size,
            gpu_device,
            *window_pixel_size,
        );
    }

    let in_the_main_menu = matches!(current_scene, Some(SceneKind::MainMenu));
    if in_the_main_menu && let Some(pointer_on_window) = pointer {
        append_commands_of_pointer_scene_main_menu(
            &mut input.commands,
            pointer_on_window,
            clicked,
            *window_size,
            projection_size,
            glyphs,
            line_height,
            camera,
        );
    }
}

/// Adds the commands of a key that is pressed down: the choose keys choose, escape goes back, and
/// P pauses or goes on in the play scene.
pub(crate) fn append_commands_of_key_down(
    commands: &mut VecDeque<InputCommand>,
    key: KeyCode,
    current_scene: Option<&SceneKind>,
) {
    const SCANCODES_CHOOSE: [KeyCode; 2] = [KeyCode::Enter, KeyCode::NumpadEnter];
    if SCANCODES_CHOOSE.contains(&key) {
        commands.push_back(InputCommand::KeyChoose);
    }

    if key == KeyCode::Escape {
        commands.push_back(InputCommand::KeyBack);
    }

    let in_the_play_scene = matches!(current_scene, Some(SceneKind::Play(_)));
    if in_the_play_scene && key == KeyCode::KeyP {
        commands.push_back(InputCommand::RequestPauseOnOff);
    }
}

/// Adds the commands of the pointer in the main menu: start is pointed when the pointer on the
/// window lies on it, and selected as well when the left button was clicked in the frame.
#[expect(
    clippy::too_many_arguments,
    reason = "the pointer, the window and the layout of the menu, as the Odin procedure reads them"
)]
pub(crate) fn append_commands_of_pointer_scene_main_menu(
    commands: &mut VecDeque<InputCommand>,
    pointer_on_window: IVec2,
    clicked: bool,
    window_size: IVec2,
    projection_size: IVec2,
    glyphs: &[Glyph],
    line_height: f32,
    camera: Camera2D,
) {
    if window_size.x <= 0 || window_size.y <= 0 {
        return;
    }

    let scale = projection_size.as_vec2() / window_size.as_vec2();
    let pointer_projection = (pointer_on_window.as_vec2() * scale).as_ivec2().as_vec2();
    let place_on_screen = calculate_place_on_screen(
        calculate_place_of_start_scene_main_menu(glyphs, line_height, projection_size),
        camera,
    );
    let start_pointed = pointer_projection.x >= place_on_screen.x
        && pointer_projection.x <= place_on_screen.x + place_on_screen.w
        && pointer_projection.y >= place_on_screen.y
        && pointer_projection.y <= place_on_screen.y + place_on_screen.h;
    if !start_pointed {
        return;
    }

    commands.push_back(InputCommand::SceneMainMenuStartPointed);
    if clicked {
        commands.push_back(InputCommand::SceneMainMenuStartSelected);
    }
}

/// Switches to the main menu, which replaces the scene.
pub(crate) fn switch_to_scene_main_menu(scene_kind: &mut Option<SceneKind>) {
    *scene_kind = Some(SceneKind::MainMenu);
    tracing::debug!("asteroid_syndicate | the scene is the main menu");
}

/// Switches to the play scene of the settings, which replaces the scene.
pub(crate) fn switch_to_scene_play(
    scene_kind: &mut Option<SceneKind>,
    game_settings: GameSettings,
) {
    *scene_kind = Some(SceneKind::Play(create_scene_play_state(game_settings)));
    tracing::debug!("asteroid_syndicate | the scene is the play scene");
}

/// Starts the log, loads the pack the program carries, sets up the graphics where the game draws,
/// gives the game its settings and switches to the main menu.
///
/// Returns whether the game is set up.
#[must_use]
pub(crate) fn try_initialize<'gpu>(
    game: &mut GameInfo<'gpu>,
    title_log: &str,
    graphics_kind: GraphicsKind<'_, 'gpu>,
) -> bool {
    start_logging(title_log, GAME_VERSION);

    const BYTES_OF_THE_PACK: &[u8] = include_bytes!("../assets/asteroid_syndicate.fen_pack");
    let Some(asset_pack) = load_pack_from_bytes(BYTES_OF_THE_PACK.to_vec()) else {
        tracing::error!(
            "asteroid_syndicate | the pack the program carries is no pack of this version"
        );
        return false;
    };

    game.render_configuration = describe_render_configuration();
    game.renderer = Renderer::new(
        WorldPass::new(
            None,
            SpritePipeline::default(),
            None,
            Vec::new(),
            create_instance_buffer(
                wgpu::BufferUsages::VERTEX,
                "asteroid_syndicate world sprites",
            ),
        ),
        UiPass::new(
            None,
            SpritePipeline::default(),
            Vec::new(),
            create_instance_buffer(wgpu::BufferUsages::VERTEX, "asteroid_syndicate ui glyphs"),
        ),
        AnalogPass::new(
            None,
            AnalogPipeline::default(),
            AnalogEffect::new(0.08, 0.3, 1.2, 0.15, 0.8, 0.07, 1.5, 0.35, 0.25, 1.0),
        ),
        None,
        None,
        None,
        None,
        IVec2::ZERO,
    );
    if !try_set_up_graphics(
        &mut game.render_configuration,
        &mut game.renderer,
        &asset_pack,
        graphics_kind,
    ) {
        return false;
    }

    setup_game(game, SETTINGS_AT_START);

    tracing::debug!("asteroid_syndicate | starting the game");

    switch_to_scene_main_menu(&mut game.current_scene);

    true
}

/// Runs a tick of the scene of the game with the commands of the tick, and switches the scene
/// when it asks for it.
pub(crate) fn update(game: &mut GameInfo<'_>, commands: &VecDeque<InputCommand>) {
    game.quit_requested = false;

    match &mut game.current_scene {
        None => {}
        Some(SceneKind::MainMenu) => {
            let result = scene_main_menu_update(commands);
            match result.request {
                SceneMainMenuRequestKind::None => {}
                SceneMainMenuRequestKind::Play => {
                    game.paused = false;
                    switch_to_scene_play(&mut game.current_scene, game.settings);
                }
                SceneMainMenuRequestKind::Quit => game.quit_requested = true,
            }
        }
        Some(SceneKind::Play(_)) => {
            let result = scene_play_update(commands, game.paused);
            game.paused = result.paused;
            if result.main_menu_requested {
                switch_to_scene_main_menu(&mut game.current_scene);
            }
        }
    }
}

/// Returns the nanoseconds since the clock started, or `u64::MAX` when they do not fit.
#[must_use]
fn read_ticks_ns(clock: Instant) -> u64 {
    u64::try_from(clock.elapsed().as_nanos()).unwrap_or(u64::MAX)
}
