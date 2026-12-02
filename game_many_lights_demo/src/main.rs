//! Many lights demo: thousands of lights and torches bounce through a cave, whose inner walls move
//! up and down and cast the shadows of the lights.
//!
//! The startup scene shows the title and the start item, which a click or the enter or space key
//! chooses. The p key pauses and continues the world, the escape key quits.

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "as in the Odin code, only the tests go through every sprite frame of the atlases"
    )
)]
mod atlas_generated;
mod atlas_sprites_generated;
mod core_asset_management;
mod core_entities;
mod core_game_info;
mod core_game_settings;
mod core_graphics;
mod core_input;
mod core_input_frame;
mod core_logging;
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
use std::process::ExitCode;
use std::time::{Duration, Instant};

use fenrir_utils::asset_management::load_pack_from_bytes;
use fenrir_utils::graphics::{COLOR_COMPONENT_MAX, Gpu, create_instance_buffer};
use fenrir_utils::math::calculate_distance_per_tick;
use fenrir_utils::physics::{FRAMES_PER_SECOND, NANOSECONDS_PER_SECOND, TICKS_PER_SECOND};
use fenrir_utils::types::{Camera2D, FColor, IRect};
use glam::IVec2;
use winit::event_loop::EventLoop;

use crate::core_game_info::GameInfo;
use crate::core_game_settings::{GameSettings, convert_meters_to_world_units as meters};
use crate::core_graphics::{
    CompositePass, CompositePipeline, LightOfPreviousTick, LightPass, LightPipeline, OverlayPass,
    OverlayPipeline, PreviousTick, Renderer, ShadowPass, WallPictureUpdate, WorldPass,
    fit_frame_textures_to_size, read_gpu_of_game, read_layer_size_of_atlases,
};
use crate::core_input::{Input, InputCommand};
use crate::core_input_frame::{
    WindowEvents, count_command_in_input, get_input_from_player,
    move_commands_of_frame_to_back_of_queue, remove_commands_from_queue_by_pointed,
};
use crate::core_logging::{start_logging, stop_logging};
use crate::core_rendering::{
    GraphicsKind, clear_lists_of_renderer, create_pixels_of_wall_picture,
    describe_render_configuration, try_set_up_graphics, update_wall_picture_with_walls_of_world,
};
use crate::core_scenes::SceneKind;
use crate::scene_game::{
    SceneGameSimulationState, SceneGameState, WALL_MAX, calculate_collider_between_ticks,
    scene_game_draw, scene_game_render_frame, scene_game_update, set_up_a_new_world_scene_game,
};
use crate::scene_startup::{
    SceneStartupState, scene_startup_draw, scene_startup_render_frame, scene_startup_update,
};

/// The title of the demo, which the log carries.
pub(crate) const GAME_TITLE: &str = "many_lights_demo";
/// The version of the demo.
pub(crate) const GAME_VERSION: &str = "0.9";

#[expect(
    clippy::too_many_lines,
    reason = "the loop of the demo stays in main, as in the Odin code"
)]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "the nanoseconds of a tick keep enough precision in f32, and the clock stays far below the size where i64 overflows"
)]
fn main() -> ExitCode {
    let clock = Instant::now();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging(GAME_TITLE, GAME_VERSION);
    let mut window_events = WindowEvents::default();

    let mut event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(event_loop_error) => {
            tracing::error!("many_lights_demo | winit could not be started: {event_loop_error}");
            stop_logging();
            return ExitCode::FAILURE;
        }
    };

    let demo_set_up = try_set_up_demo(
        &mut game,
        GraphicsKind::Window {
            event_loop: &mut event_loop,
            window_events: &mut window_events,
        },
    );

    if !demo_set_up {
        tracing::error!("many_lights_demo | the demo could not be set up");
        stop_logging();
        return ExitCode::FAILURE;
    }

    let nanoseconds_per_second = NANOSECONDS_PER_SECOND.unsigned_abs();
    let frame_ns = nanoseconds_per_second / u64::from(FRAMES_PER_SECOND.unsigned_abs());
    let tick_ns = nanoseconds_per_second / u64::from(TICKS_PER_SECOND.unsigned_abs());
    let ticks_ns_loop_start = read_ticks_ns(clock);
    let mut frame_deadline = ticks_ns_loop_start + frame_ns;
    let mut tick_deadline = ticks_ns_loop_start;
    let mut frame_input = Input::new();
    let mut commands_until_the_tick = Input::new().commands;
    loop {
        get_input_from_player(
            &mut frame_input,
            &mut event_loop,
            &mut window_events,
            &mut game.renderer.world.target,
            &mut game.renderer.light.target,
            &mut game.renderer.output_texture,
            &mut game.renderer.frame_size,
            &mut game.window_size,
            &mut game.window_pixel_size,
            &mut game.window_minimized,
            game.render_configuration.window.as_deref(),
            game.render_configuration.surface.as_mut(),
            game.render_configuration.projection_size,
            game.render_configuration
                .gpu_device
                .as_ref()
                .map(read_gpu_of_game),
            game.renderer.light.light_format,
            game.render_configuration.frect_start_item,
            game.camera,
        );
        let window_close_requests =
            count_command_in_input(&frame_input.commands, InputCommand::RequestCloseWindow);
        let quit_requests =
            count_command_in_input(&frame_input.commands, InputCommand::QuitRequested);
        if window_close_requests > 0 || quit_requests > 0 {
            break;
        }

        move_commands_of_frame_to_back_of_queue(
            &mut frame_input.commands,
            &mut commands_until_the_tick,
        );

        let ticks_ns_tick_start = read_ticks_ns(clock);
        let mut ticks_run_in_the_frame = 0;

        const TICKS_PER_FRAME_MAX: i32 = 4;
        while ticks_run_in_the_frame < TICKS_PER_FRAME_MAX && ticks_ns_tick_start >= tick_deadline {
            take_previous_tick_of_world(
                &mut game.renderer.previous_tick,
                game.current_scene.as_ref(),
            );
            update(&mut game, &mut commands_until_the_tick);
            tick_deadline += tick_ns;
            ticks_run_in_the_frame += 1;
        }

        if ticks_ns_tick_start >= tick_deadline {
            tick_deadline = ticks_ns_tick_start + tick_ns;
        }

        if !game.window_minimized {
            let ticks_ns_draw_start = read_ticks_ns(clock);
            let alpha = ((ticks_ns_draw_start as i64 - tick_deadline as i64 + tick_ns as i64)
                as f32
                / tick_ns as f32)
                .clamp(0.0, 1.0);
            draw(&mut game, alpha);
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

    tracing::debug!("many_lights_demo | the demo has stopped");
    stop_logging();

    ExitCode::SUCCESS
}

/// Gives the demo the camera, the settings it starts with, and a world that is not paused.
pub(crate) fn setup_game(game: &mut GameInfo<'_>) {
    game.camera = Camera2D::new(IVec2::new(0, 0), 1.0);
    game.paused = false;

    const SETTINGS_AT_START: GameSettings = GameSettings {
        edge_thickness: meters(0.32),
        light_size: meters(0.32),
        light_speed_fastest_meters_per_second: meters(4.0),
        light_speed_slowest_meters_per_second: meters(1.0),
        placement_tries: 1000,
        seed: 20_260_914,
        wall_length: meters(2.0),
        wall_reach_meters: meters(10.0),
        wall_speed_meters_per_second: meters(1.0),
        wall_thickness: meters(0.32),
    };
    game.settings = SETTINGS_AT_START;
}

/// Returns the name of a scene, or `None` without a scene.
#[must_use]
pub(crate) const fn determine_scene_name_based_on_game_info(
    scene_kind: Option<&SceneKind>,
) -> Option<&'static str> {
    match scene_kind {
        Some(SceneKind::Startup(_)) => Some("STARTUP"),
        Some(SceneKind::Game(_)) => Some("GAME"),
        None => None,
    }
}

/// Draws the scene of the demo, between the last tick and this one by alpha.
#[expect(
    clippy::too_many_lines,
    reason = "the frame of every scene is drawn in one place, as the Odin procedure does"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the counts of the last tick are found as the Odin procedure finds them"
)]
pub(crate) fn draw(game: &mut GameInfo<'_>, alpha: f32) {
    let scene_kind_name =
        determine_scene_name_based_on_game_info(game.current_scene.as_ref()).unwrap_or("");
    let scene_switched = scene_kind_name != game.renderer.shadow.scene_kind_name_drawn;
    game.renderer.shadow.scene_kind_name_drawn = scene_kind_name;

    clear_lists_of_renderer(
        &mut game.renderer.light.glows,
        &mut game.renderer.light.torches,
        &mut game.renderer.light.torch_beam_cosine,
        &mut game.renderer.composite.frames,
        &mut game.renderer.composite.pipeline,
        &mut game.renderer.overlay.sprites,
        &mut game.renderer.overlay.glyphs,
    );
    let camera = game.camera;
    let gpu_device = game
        .render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game);
    let layer_size = read_layer_size_of_atlases(game.renderer.atlases.as_ref());
    match &game.current_scene {
        None => {}
        Some(SceneKind::Startup(scene_state)) => {
            let font_page = &game.render_configuration.font_page;
            scene_startup_draw(
                &mut game.renderer.overlay.glyphs,
                layer_size,
                scene_state.start_hovered,
                &game.render_configuration.scene_startup_look,
                font_page.line_height,
                &font_page.glyphs,
                game.render_configuration.projection_size,
                game.render_configuration.frect_start_item.x,
                game.render_configuration.frect_start_item.y,
            );
            scene_startup_render_frame(
                &mut game.renderer,
                gpu_device,
                game.render_configuration.surface.as_ref(),
                game.render_configuration.output_clear_color,
                game.render_configuration.projection,
                camera,
            );
        }
        Some(SceneKind::Game(scene_state)) => {
            let world_state = &scene_state.world_state;
            let previous_tick_of_the_scene =
                game.renderer.previous_tick.scene_kind_name == scene_kind_name;
            let mut light_count_before = 0;
            let mut wall_count_before = 0;
            if previous_tick_of_the_scene {
                light_count_before = game
                    .renderer
                    .previous_tick
                    .light_count
                    .min(world_state.light_count);
                wall_count_before = game
                    .renderer
                    .previous_tick
                    .wall_count
                    .min(world_state.wall_count);
            }

            const TICKS_OF_A_MOVE_MAX: i32 = 4;
            let wall_distance_max = TICKS_OF_A_MOVE_MAX
                * calculate_distance_per_tick(game.settings.wall_speed_meters_per_second);
            let light_distance_max = TICKS_OF_A_MOVE_MAX
                * calculate_distance_per_tick(game.settings.light_speed_fastest_meters_per_second);
            let wall_places_before = game
                .renderer
                .previous_tick
                .wall_places
                .get(..wall_count_before)
                .unwrap_or_default();
            let mut walls_drawn = [IRect::default(); WALL_MAX];
            for ((wall_drawn, wall), wall_id) in walls_drawn
                .iter_mut()
                .zip(
                    world_state
                        .walls
                        .get(..world_state.wall_count)
                        .unwrap_or_default(),
                )
                .zip(0..)
            {
                *wall_drawn = calculate_collider_between_ticks(
                    wall.collider,
                    wall_places_before.get(wall_id).copied(),
                    wall_distance_max,
                    alpha,
                )
                .unwrap_or(wall.collider);
            }

            let wall_colliders_drawn = walls_drawn
                .get(..world_state.wall_count)
                .unwrap_or_default();
            let wall_picture_drawn_whole = update_wall_picture_with_walls_of_world(
                wall_colliders_drawn,
                scene_switched,
                &mut game.renderer.shadow.wall_pixels,
                &mut game.renderer.shadow.wall_picture_update,
                COLOR_COMPONENT_MAX,
            );
            let lights_of_the_world = world_state
                .lights
                .get(..world_state.light_count)
                .unwrap_or_default();
            scene_game_draw(
                &mut game.renderer.light.glows,
                &mut game.renderer.light.torches,
                &mut game.renderer.light.torch_beam_cosine,
                &mut game.renderer.composite.frames,
                &mut game.renderer.composite.pipeline,
                game.renderer.composite.ambient_light,
                &mut game.renderer.overlay.sprites,
                layer_size,
                lights_of_the_world,
                game.renderer
                    .previous_tick
                    .lights
                    .get(..light_count_before)
                    .unwrap_or_default(),
                light_distance_max,
                alpha,
                wall_colliders_drawn,
                game.render_configuration.scene_game_look,
                camera,
                game.render_configuration.projection_size,
            );
            let wall_pixels = std::mem::take(&mut game.renderer.shadow.wall_pixels);
            let wall_picture_update = game.renderer.shadow.wall_picture_update;
            scene_game_render_frame(
                &mut game.renderer,
                gpu_device,
                game.render_configuration.surface.as_ref(),
                game.render_configuration.output_clear_color,
                game.render_configuration.projection,
                game.render_configuration.shadow_direction_count,
                &wall_pixels,
                wall_picture_drawn_whole,
                wall_picture_update
                    .regions_to_upload
                    .get(..wall_picture_update.region_count)
                    .unwrap_or_default(),
                camera,
            );
            game.renderer.shadow.wall_pixels = wall_pixels;
        }
    }
}

/// Switches to the game scene with a new world that is not paused.
pub(crate) fn set_up_a_new_world(game: &mut GameInfo<'_>) {
    game.paused = false;
    let game_settings = game.settings;
    let Some(world_state) = switch_world_to_scene_of_game(&mut game.current_scene) else {
        return;
    };

    set_up_a_new_world_scene_game(world_state, game_settings);

    tracing::debug!(
        "many_lights_demo | a new world is set up with {} walls and {} lights",
        world_state.wall_count,
        world_state.light_count
    );
}

/// Replaces the scene with a new game scene with an empty world.
///
/// Returns the world of the new game scene.
#[must_use]
pub(crate) fn switch_world_to_scene_of_game(
    scene_kind: &mut Option<SceneKind>,
) -> Option<&mut SceneGameSimulationState> {
    let scene_state = Box::new(SceneGameState::default());

    *scene_kind = Some(SceneKind::Game(scene_state));

    match scene_kind {
        Some(SceneKind::Game(scene_state)) => Some(&mut scene_state.world_state),
        Some(SceneKind::Startup(_)) | None => None,
    }
}

/// Replaces the scene with a new startup scene.
pub(crate) fn switch_world_to_scene_of_startup(scene_kind: &mut Option<SceneKind>) {
    let scene_state = Box::new(SceneStartupState::new());

    *scene_kind = Some(SceneKind::Startup(scene_state));
}

/// Keeps the places of the lights and the walls of the tick, to draw between this tick and the
/// next.
pub(crate) fn take_previous_tick_of_world(
    previous_tick: &mut PreviousTick,
    scene_kind: Option<&SceneKind>,
) {
    previous_tick.scene_kind_name =
        determine_scene_name_based_on_game_info(scene_kind).unwrap_or("");
    previous_tick.light_count = 0;
    previous_tick.wall_count = 0;
    match scene_kind {
        None | Some(SceneKind::Startup(_)) => {}
        Some(SceneKind::Game(scene_state)) => {
            let world_state = &scene_state.world_state;
            for (light_before, light) in previous_tick.lights.iter_mut().zip(
                world_state
                    .lights
                    .get(..world_state.light_count)
                    .unwrap_or_default(),
            ) {
                *light_before = LightOfPreviousTick::new(
                    IVec2::new(light.collider.x, light.collider.y),
                    light.velocity,
                );
            }

            for (wall_place, wall) in previous_tick.wall_places.iter_mut().zip(
                world_state
                    .walls
                    .get(..world_state.wall_count)
                    .unwrap_or_default(),
            ) {
                *wall_place = IVec2::new(wall.collider.x, wall.collider.y);
            }

            previous_tick.light_count = world_state.light_count;
            previous_tick.wall_count = world_state.wall_count;
        }
    }
}

/// Loads the pack the program carries, sets up the graphics where the demo draws, gives the demo
/// its settings and switches to the startup scene.
///
/// Returns whether the demo is set up.
#[must_use]
pub(crate) fn try_set_up_demo<'gpu>(
    game: &mut GameInfo<'gpu>,
    graphics_kind: GraphicsKind<'_, 'gpu>,
) -> bool {
    tracing::debug!("many_lights_demo | starting many_lights_demo");

    const BYTES_OF_THE_PACK: &[u8] = include_bytes!("../assets/many_lights_demo.fen_pack");
    let Some(asset_pack) = load_pack_from_bytes(BYTES_OF_THE_PACK.to_vec()) else {
        tracing::error!(
            "many_lights_demo | the pack the program carries is no pack of this version"
        );
        return false;
    };

    let mut render_configuration = describe_render_configuration();

    const SHADOW_MAP_STEP: f32 = 2.0;
    const SHADOW_MAP_THREAD_COUNT: u32 = 64;
    const AMBIENT_LIGHT_AT_THE_START: f32 = 0.05;
    let mut renderer = Renderer::new(
        ShadowPass::new(
            None,
            None,
            None,
            None,
            0,
            wgpu::TextureFormat::R8Unorm,
            SHADOW_MAP_STEP,
            SHADOW_MAP_THREAD_COUNT,
            Vec::new(),
            WallPictureUpdate::default(),
            "",
        ),
        WorldPass::new(None, FColor::new(0.5, 0.5, 0.5, 1.0)),
        LightPass::new(
            None,
            LightPipeline::default(),
            None,
            Vec::new(),
            Vec::new(),
            create_instance_buffer(
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE,
                "many_lights_demo light glows",
            ),
            create_instance_buffer(
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE,
                "many_lights_demo light torches",
            ),
            0.0,
            FColor::new(0.0, 0.0, 0.0, 0.0),
            wgpu::TextureFormat::Rgba16Float,
        ),
        CompositePass::new(
            None,
            CompositePipeline::default(),
            Vec::new(),
            create_instance_buffer(
                wgpu::BufferUsages::VERTEX,
                "many_lights_demo composite frames",
            ),
            AMBIENT_LIGHT_AT_THE_START,
        ),
        OverlayPass::new(
            None,
            OverlayPipeline::default(),
            Vec::new(),
            Vec::new(),
            create_instance_buffer(
                wgpu::BufferUsages::VERTEX,
                "many_lights_demo overlay sprites",
            ),
            create_instance_buffer(
                wgpu::BufferUsages::VERTEX,
                "many_lights_demo overlay glyphs",
            ),
        ),
        None,
        None,
        None,
        None,
        IVec2::ZERO,
        PreviousTick::default(),
    );
    let graphics_set_up = try_set_up_graphics(
        &mut render_configuration,
        &mut renderer,
        GAME_VERSION,
        &asset_pack,
        graphics_kind,
    );
    if !graphics_set_up {
        return false;
    }

    game.render_configuration = render_configuration;
    game.renderer = renderer;
    if !try_set_up_game(game) {
        tracing::debug!("many_lights_demo | the demo has stopped");
        return false;
    }

    tracing::debug!("many_lights_demo | starting the demo");

    switch_world_to_scene_of_startup(&mut game.current_scene);

    let scene_kind_name =
        determine_scene_name_based_on_game_info(game.current_scene.as_ref()).unwrap_or("");
    tracing::debug!("many_lights_demo | the game started in the first scene: {scene_kind_name}");

    true
}

/// Gives the demo its settings and the wall picture.
///
/// Returns whether the wall picture could be allocated.
#[must_use]
pub(crate) fn try_set_up_game(game: &mut GameInfo<'_>) -> bool {
    setup_game(game);

    let Some(wall_pixels_of_the_picture) = create_pixels_of_wall_picture() else {
        return false;
    };

    game.renderer.shadow.wall_pixels = wall_pixels_of_the_picture;

    true
}

/// Runs a tick of the scene of the demo with the commands of the tick, and starts a new world
/// when the startup scene asks for it. The commands that are not of the pointer are used up.
pub(crate) fn update(game: &mut GameInfo<'_>, commands: &mut VecDeque<InputCommand>) {
    match &mut game.current_scene {
        None => {}
        Some(SceneKind::Startup(scene_state)) => {
            let outcome = scene_startup_update(&mut scene_state.start_hovered, commands);
            if outcome.start_chosen {
                const ZOOM_AT_THE_START: f32 = 0.75;
                game.camera = Camera2D::new(IVec2::new(0, 0), ZOOM_AT_THE_START);
                set_up_a_new_world(game);
            }
        }
        Some(SceneKind::Game(scene_state)) => {
            let outcome = scene_game_update(
                &mut scene_state.world_state,
                game.settings.edge_thickness,
                game.settings.wall_speed_meters_per_second,
                game.settings.wall_reach_meters,
                game.paused,
                commands,
            );
            game.paused = outcome.paused;
        }
    }

    remove_commands_from_queue_by_pointed(commands, false);
}

/// Fits the frame textures to the size of the window in pixels when the window changed its size
/// in the frame.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn update_controls_frame(
    world_target: &mut Option<wgpu::Texture>,
    light_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    gpu_device: Option<&Gpu>,
    light_format: wgpu::TextureFormat,
    window_pixel_size: IVec2,
    frame_input: &Input,
) {
    let window_resizes = count_command_in_input(&frame_input.commands, InputCommand::WindowResized);
    if window_resizes > 0
        && let Some(gpu_device) = gpu_device
    {
        let _textures_fit = fit_frame_textures_to_size(
            world_target,
            light_target,
            output_texture,
            frame_size,
            gpu_device,
            light_format,
            window_pixel_size,
        );
    }
}

/// Returns the nanoseconds since the clock started, or `u64::MAX` when they do not fit.
#[must_use]
fn read_ticks_ns(clock: Instant) -> u64 {
    u64::try_from(clock.elapsed().as_nanos()).unwrap_or(u64::MAX)
}
