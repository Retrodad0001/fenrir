use fenrir_utils::ai::calculate_count_cells_grid;
use fenrir_utils::math::{
    METER, calculate_center_collider, calculate_screen_rect_in_world, convert_irect_to_frect,
};
use fenrir_utils::test_helpers::{create_gpu_of_the_test, read_pixel_image_by_place};
use fenrir_utils::types::{Camera2D, IRect};
use glam::IVec2;

use crate::atlas_generated::AtlasSpriteKind;
use crate::core_debug::try_start_debug_interface;
use crate::core_entities::{
    Bomb, Door, ENEMY_KIND_COUNT, ENEMY_KINDS, Enemy, EnemyKind, EnemyStateKind, Explosion,
    PICKUP_KIND_COUNT, PICKUP_KINDS, Particle, Pickup, Player, Wall, read_of_enemy_kind,
};
use crate::core_game_info::GameInfo;
use crate::core_graphics::{read_gpu_of_game, read_layer_size_of_atlases};
use crate::core_input::{Input, InputCommand, WindowEvents};
use crate::core_rendering::{GraphicsKind, PIXELS_PER_METER, WINDOW_SIZE};
use crate::render_test_helpers::{
    CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST, CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
    calculate_place_on_screen, count_instances_of_atlas_sprite, drag_debug_camera_in_render_test,
    draw_frame_and_take_snapshot, expect_that_every_atlas_sprite_is_recorded,
    expect_that_every_collider_reached_pixels, expect_that_every_entity_of_world_reached_pixels,
    expect_that_every_sprite_lies_inside_window, expect_that_every_sprite_of_scene_reached_pixels,
    expect_that_f12_shows_debug_interface_in_scene,
    expect_that_scene_reaches_screen_without_debug_interface, get_input_from_player_in_render_test,
    has_rect_intersection_float, press_f12_and_zoom_debug_camera, press_f12_in_render_test,
    resize_window_of_render_test, run_controls_with_commands_in_render_test,
    stop_game_of_render_test,
};
use crate::scene_game::{
    BOMB_MAX, LEVEL_CELL_MAX, LevelCell, PARTICLE_ANGLE_UNIT, calculate_arms_of_blast,
    calculate_blocking_and_walkable_cells_of_level, calculate_collider_of_size_in_cell,
    calculate_size_of_level, determine_progress_based_on_world, read_of_pickup_kind,
    seed_generator_of_world, write_at,
};
use crate::scenes::{
    read_world_state_of_game, read_world_state_of_game_mut, switch_world_to_scene_of_game,
};
use crate::test_helper::is_collider_on_snapshot;
use crate::view::{determine_camera_based_on_player, determine_view_camera_based_on_debug_info};
use crate::world_constants::TILE_SIZE;
use crate::{draw, set_up_game, try_initialize};

const CAMERA_AT_THE_CORNER_OF_THE_WORLD: Camera2D = Camera2D {
    corner: IVec2::new(0, 0),
    zoom_factor: 1.0,
};
const CAMERA_THAT_FITS_THE_LEVEL_BELOW_THE_HUD: Camera2D = Camera2D {
    corner: IVec2::new(-40, -24),
    zoom_factor: 1.0,
};
const COLLIDER_OF_THE_BAT_RIGHT_OF_THE_VIEW: IRect = IRect {
    x: 4 * METER,
    y: METER / 2,
    w: 16 * METER / 100,
    h: 16 * METER / 100,
};
const NOTCHES_TO_THE_ZOOM_LIMIT: usize = 7;

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn integration_assert_that_entity_is_drawn_after_debug_camera_moves_to_it() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");
    if !game.debug_info.ui_started {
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

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    let index_of_the_bat =
        read_world_state_of_game(game.current_scene.as_ref()).and_then(|world_state| {
            world_state
                .enemies
                .get(..world_state.enemy_count)
                .unwrap_or(&[])
                .iter()
                .map(|enemy| &enemy.kind)
                .rposition(|kind| *kind == EnemyKind::Bat)
        });
    assert!(
        index_of_the_bat.is_some(),
        "the world of the test holds a bat"
    );
    let Some(index_of_the_bat) = index_of_the_bat else {
        return;
    };

    if let Some(collider_of_the_bat) = read_world_state_of_game_mut(game.current_scene.as_mut())
        .and_then(|world_state| {
            world_state
                .enemies
                .get_mut(index_of_the_bat)
                .map(|enemy| &mut enemy.collider)
        })
    {
        const CURRENT_COLLIDER_OF_THE_BAT: IRect = IRect {
            x: 176 * METER / 100,
            y: METER / 2,
            w: 16 * METER / 100,
            h: 16 * METER / 100,
        };
        *collider_of_the_bat = CURRENT_COLLIDER_OF_THE_BAT;
    }
    game.camera = CAMERA_THAT_FITS_THE_LEVEL_BELOW_THE_HUD;

    press_f12_and_zoom_debug_camera(
        &mut game.debug_enabled,
        &mut game.debug_info,
        game.camera,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
        NOTCHES_TO_THE_ZOOM_LIMIT,
        InputCommand::DebugMouseZoomIn,
    );
    draw(&mut game, 0.0, None, 1.0);
    let instances_before_the_move = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Bat0,
    );
    assert_eq!(
        instances_before_the_move, 0,
        "the bat beside the zoomed view should not be drawn before the debug camera moves, it has {instances_before_the_move} instances"
    );

    const CURRENT_DRAG_TO_THE_LEFT: IVec2 = IVec2::new(-160, 0);
    drag_debug_camera_in_render_test(
        game.debug_enabled,
        &mut game.debug_info,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
        CURRENT_DRAG_TO_THE_LEFT,
    );
    draw(&mut game, 0.0, None, 1.0);

    let instances_of_the_bat = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Bat0,
    );

    const EXPECTED_INSTANCES_OF_THE_BAT: usize = 1;
    assert_eq!(
        instances_of_the_bat, EXPECTED_INSTANCES_OF_THE_BAT,
        "the instances of the bat after the debug camera moved over it should be {EXPECTED_INSTANCES_OF_THE_BAT}, they are {instances_of_the_bat}"
    );

    stop_game_of_render_test(&mut game);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn integration_assert_that_entity_leaves_draw_data_after_debug_camera_zooms_in() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");
    if !game.debug_info.ui_started {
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

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    let index_of_the_bat =
        read_world_state_of_game(game.current_scene.as_ref()).and_then(|world_state| {
            world_state
                .enemies
                .get(..world_state.enemy_count)
                .unwrap_or(&[])
                .iter()
                .map(|enemy| &enemy.kind)
                .rposition(|kind| *kind == EnemyKind::Bat)
        });
    assert!(
        index_of_the_bat.is_some(),
        "the world of the test holds a bat"
    );
    let Some(index_of_the_bat) = index_of_the_bat else {
        return;
    };

    if let Some(collider_of_the_bat) = read_world_state_of_game_mut(game.current_scene.as_mut())
        .and_then(|world_state| {
            world_state
                .enemies
                .get_mut(index_of_the_bat)
                .map(|enemy| &mut enemy.collider)
        })
    {
        const CURRENT_COLLIDER_OF_THE_BAT: IRect = IRect {
            x: 0,
            y: 2 * METER / 10,
            w: 16 * METER / 100,
            h: 16 * METER / 100,
        };
        *collider_of_the_bat = CURRENT_COLLIDER_OF_THE_BAT;
    }
    game.camera = CAMERA_THAT_FITS_THE_LEVEL_BELOW_THE_HUD;

    draw(&mut game, 0.0, None, 1.0);
    let instances_before_the_zoom = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Bat0,
    );
    assert!(
        instances_before_the_zoom > 0,
        "the bat at the edge of the view should be drawn before the debug camera zooms in, it has {instances_before_the_zoom} instances"
    );

    press_f12_and_zoom_debug_camera(
        &mut game.debug_enabled,
        &mut game.debug_info,
        game.camera,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
        NOTCHES_TO_THE_ZOOM_LIMIT,
        InputCommand::DebugMouseZoomIn,
    );
    draw(&mut game, 0.0, None, 1.0);

    let instances_of_the_bat = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Bat0,
    );

    const EXPECTED_INSTANCES_OF_THE_BAT: usize = 0;
    assert_eq!(
        instances_of_the_bat, EXPECTED_INSTANCES_OF_THE_BAT,
        "the instances of the bat after the debug camera zoomed in away from it should be {EXPECTED_INSTANCES_OF_THE_BAT}, they are {instances_of_the_bat}"
    );

    stop_game_of_render_test(&mut game);
}

#[test]
fn integration_assert_that_entity_outside_game_camera_is_not_drawn() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    let index_of_the_bat =
        read_world_state_of_game(game.current_scene.as_ref()).and_then(|world_state| {
            world_state
                .enemies
                .get(..world_state.enemy_count)
                .unwrap_or(&[])
                .iter()
                .map(|enemy| &enemy.kind)
                .rposition(|kind| *kind == EnemyKind::Bat)
        });
    assert!(
        index_of_the_bat.is_some(),
        "the world of the test holds a bat"
    );
    let Some(index_of_the_bat) = index_of_the_bat else {
        return;
    };

    if let Some(collider_of_the_bat) = read_world_state_of_game_mut(game.current_scene.as_mut())
        .and_then(|world_state| {
            world_state
                .enemies
                .get_mut(index_of_the_bat)
                .map(|enemy| &mut enemy.collider)
        })
    {
        *collider_of_the_bat = COLLIDER_OF_THE_BAT_RIGHT_OF_THE_VIEW;
    }
    game.camera = CAMERA_AT_THE_CORNER_OF_THE_WORLD;

    draw(&mut game, 0.0, None, 1.0);
    let instances_of_the_slime = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Slime0,
    );
    assert!(
        instances_of_the_slime > 0,
        "the slime inside the view of the camera of the game should be drawn, it has {instances_of_the_slime} instances"
    );

    let instances_of_the_bat = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Bat0,
    );

    const EXPECTED_INSTANCES_OF_THE_BAT: usize = 0;
    assert_eq!(
        instances_of_the_bat, EXPECTED_INSTANCES_OF_THE_BAT,
        "the instances of a bat outside the view of the camera of the game should be {EXPECTED_INSTANCES_OF_THE_BAT}, they are {instances_of_the_bat}"
    );

    stop_game_of_render_test(&mut game);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn integration_assert_that_entity_outside_view_is_drawn_after_debug_camera_zooms_out() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");
    if !game.debug_info.ui_started {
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

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    let index_of_the_bat =
        read_world_state_of_game(game.current_scene.as_ref()).and_then(|world_state| {
            world_state
                .enemies
                .get(..world_state.enemy_count)
                .unwrap_or(&[])
                .iter()
                .map(|enemy| &enemy.kind)
                .rposition(|kind| *kind == EnemyKind::Bat)
        });
    assert!(
        index_of_the_bat.is_some(),
        "the world of the test holds a bat"
    );
    let Some(index_of_the_bat) = index_of_the_bat else {
        return;
    };

    if let Some(collider_of_the_bat) = read_world_state_of_game_mut(game.current_scene.as_mut())
        .and_then(|world_state| {
            world_state
                .enemies
                .get_mut(index_of_the_bat)
                .map(|enemy| &mut enemy.collider)
        })
    {
        *collider_of_the_bat = COLLIDER_OF_THE_BAT_RIGHT_OF_THE_VIEW;
    }
    game.camera = CAMERA_AT_THE_CORNER_OF_THE_WORLD;

    draw(&mut game, 0.0, None, 1.0);
    let instances_before_the_zoom = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Bat0,
    );
    assert_eq!(
        instances_before_the_zoom, 0,
        "the bat outside the view should not be drawn before the debug camera zooms out, it has {instances_before_the_zoom} instances"
    );

    press_f12_and_zoom_debug_camera(
        &mut game.debug_enabled,
        &mut game.debug_info,
        game.camera,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
        NOTCHES_TO_THE_ZOOM_LIMIT,
        InputCommand::DebugMouseZoomOut,
    );
    draw(&mut game, 0.0, None, 1.0);

    let instances_of_the_bat = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Bat0,
    );

    const EXPECTED_INSTANCES_OF_THE_BAT: usize = 1;
    assert_eq!(
        instances_of_the_bat, EXPECTED_INSTANCES_OF_THE_BAT,
        "the instances of the bat after the debug camera zoomed out over it should be {EXPECTED_INSTANCES_OF_THE_BAT}, they are {instances_of_the_bat}"
    );

    stop_game_of_render_test(&mut game);
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "same casts as the Odin test, on the whole pixels of the corner of the door"
)]
fn integration_assert_that_visible_door_outside_level_is_not_drawn() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_DOOR_VISIBLE: bool = true;
    const CURRENT_CELL_OUTSIDE_THE_LEVEL: IVec2 = IVec2::new(-1, -1);
    world_state_game.level_grid.door =
        Door::new(CURRENT_CELL_OUTSIDE_THE_LEVEL, CURRENT_DOOR_VISIBLE);
    let place_of_the_door = convert_irect_to_frect(
        calculate_collider_of_size_in_cell(CURRENT_CELL_OUTSIDE_THE_LEVEL, TILE_SIZE, TILE_SIZE),
        METER / PIXELS_PER_METER,
    );

    const CURRENT_ZOOM_FACTOR: f32 = 1.0;
    game.camera = Camera2D::new(
        IVec2::new(place_of_the_door.x as i32, place_of_the_door.y as i32),
        CURRENT_ZOOM_FACTOR,
    );
    let projection_size = game.render_configuration.projection_size;
    let view_of_the_camera = calculate_screen_rect_in_world(
        determine_view_camera_based_on_debug_info(
            game.debug_enabled,
            game.debug_info.debug_camera,
            game.camera,
            game.current_scene.as_ref(),
        ),
        projection_size,
    );
    let view_found = view_of_the_camera.is_some();
    let view_of_the_camera = view_of_the_camera.unwrap_or_default();
    assert!(
        view_found
            && has_rect_intersection_float(
                place_of_the_door,
                convert_irect_to_frect(view_of_the_camera, 1)
            ),
        "the view {view_of_the_camera:?} of the camera shows the place {place_of_the_door:?} of the door outside the level"
    );

    draw(&mut game, 0.0, None, 1.0);
    let instances_of_the_door = count_instances_of_atlas_sprite(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        AtlasSpriteKind::Door0,
    );

    const EXPECTED_INSTANCES_OF_THE_DOOR: usize = 0;
    assert_eq!(
        instances_of_the_door, EXPECTED_INSTANCES_OF_THE_DOOR,
        "the instances of a visible door whose cell lies outside the level should be {EXPECTED_INSTANCES_OF_THE_DOOR}, they are {instances_of_the_door}"
    );

    stop_game_of_render_test(&mut game);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn render_test_assert_that_camera_zoom_scales_scene_game_on_screen() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");
    if !game.debug_info.ui_started {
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

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    game.camera = CAMERA_THAT_FITS_THE_LEVEL_BELOW_THE_HUD;

    const CURRENT_COLLIDERS_VISIBLE: bool = false;
    game.debug_info.colliders_visible = CURRENT_COLLIDERS_VISIBLE;

    const CURRENT_SHAKE: i32 = 0;
    game.shake = CURRENT_SHAKE;

    let snapshot_at_the_start = draw_frame_and_take_snapshot(&mut game);
    assert!(
        snapshot_at_the_start.is_some(),
        "the frame before F12 is read back"
    );
    let Some(snapshot_at_the_start) = snapshot_at_the_start else {
        return;
    };

    press_f12_in_render_test(
        &mut game.debug_enabled,
        &mut game.debug_info,
        game.camera,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
    );
    let camera_before_the_zoom = determine_view_camera_based_on_debug_info(
        game.debug_enabled,
        game.debug_info.debug_camera,
        game.camera,
        game.current_scene.as_ref(),
    );
    let snapshot_before_the_zoom = draw_frame_and_take_snapshot(&mut game);
    assert!(
        snapshot_before_the_zoom.is_some(),
        "the frame of the debug view before the zoom is read back"
    );
    let Some(snapshot_before_the_zoom) = snapshot_before_the_zoom else {
        return;
    };

    run_controls_with_commands_in_render_test(
        game.debug_enabled,
        &mut game.debug_info,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
        &[InputCommand::DebugMouseZoomIn],
    );
    let camera_after_the_zoom = determine_view_camera_based_on_debug_info(
        game.debug_enabled,
        game.debug_info.debug_camera,
        game.camera,
        game.current_scene.as_ref(),
    );
    let snapshot_after_the_zoom = draw_frame_and_take_snapshot(&mut game);
    assert!(
        snapshot_after_the_zoom.is_some(),
        "the frame of the debug view after the zoom is read back"
    );
    let Some(snapshot_after_the_zoom) = snapshot_after_the_zoom else {
        return;
    };

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game
            .is_some_and(|world_state_game| world_state_game.level_grid.wall_solid_count > 0),
        "the world of the test is in the game scene and holds a solid wall"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let collider_of_the_wall = calculate_collider_of_size_in_cell(
        world_state_game
            .level_grid
            .walls_solid
            .first()
            .copied()
            .unwrap_or_default(),
        TILE_SIZE,
        TILE_SIZE,
    );
    let place_of_the_wall = convert_irect_to_frect(collider_of_the_wall, METER / PIXELS_PER_METER);
    let place_before_the_zoom =
        calculate_place_on_screen(place_of_the_wall, camera_before_the_zoom);
    let place_after_the_zoom = calculate_place_on_screen(place_of_the_wall, camera_after_the_zoom);
    assert!(
        !has_rect_intersection_float(place_before_the_zoom, place_after_the_zoom),
        "the zoom from {} to {} takes the solid wall on the screen from {place_before_the_zoom:?} to a place apart, it takes it to {place_after_the_zoom:?}",
        camera_before_the_zoom.zoom_factor,
        camera_after_the_zoom.zoom_factor
    );

    let pixel_of_the_background = read_pixel_image_by_place(
        &snapshot_at_the_start.pixels,
        snapshot_at_the_start.size,
        IVec2::new(0, 0),
    );
    let the_wall_reached_the_pixels_before_the_zoom = is_collider_on_snapshot(
        &snapshot_before_the_zoom,
        collider_of_the_wall,
        pixel_of_the_background,
        game.render_configuration.projection_size,
        camera_before_the_zoom,
    );
    assert!(
        the_wall_reached_the_pixels_before_the_zoom,
        "the solid wall reaches the pixels at {place_before_the_zoom:?} under the camera before the zoom"
    );

    let the_wall_reached_the_pixels_after_the_zoom = is_collider_on_snapshot(
        &snapshot_after_the_zoom,
        collider_of_the_wall,
        pixel_of_the_background,
        game.render_configuration.projection_size,
        camera_after_the_zoom,
    );

    const EXPECTED_THE_WALL_REACHED_THE_PIXELS: bool = true;
    assert_eq!(
        the_wall_reached_the_pixels_after_the_zoom, EXPECTED_THE_WALL_REACHED_THE_PIXELS,
        "that the solid wall reached the pixels at {place_after_the_zoom:?} under the zoomed camera should be {EXPECTED_THE_WALL_REACHED_THE_PIXELS}, it is {the_wall_reached_the_pixels_after_the_zoom}"
    );

    stop_game_of_render_test(&mut game);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn render_test_assert_that_colliders_of_scene_game_reach_screen() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");
    if !game.debug_info.ui_started {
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

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    press_f12_in_render_test(
        &mut game.debug_enabled,
        &mut game.debug_info,
        game.camera,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
    );
    game.debug_info.colliders_visible = false;

    const CURRENT_FRAMES_UNTIL_THE_INTERFACE_SHOWS: usize = 2;
    for _ in 0..CURRENT_FRAMES_UNTIL_THE_INTERFACE_SHOWS - 1 {
        draw(&mut game, 0.0, None, 1.0);
    }
    let snapshot_without_the_colliders = draw_frame_and_take_snapshot(&mut game);
    assert!(
        snapshot_without_the_colliders.is_some(),
        "the frame without the colliders is read back"
    );
    let Some(snapshot_without_the_colliders) = snapshot_without_the_colliders else {
        return;
    };

    game.debug_info.colliders_visible = true;
    for _ in 0..CURRENT_FRAMES_UNTIL_THE_INTERFACE_SHOWS - 1 {
        draw(&mut game, 0.0, None, 1.0);
    }
    let snapshot_with_the_colliders = draw_frame_and_take_snapshot(&mut game);
    assert!(
        snapshot_with_the_colliders.is_some(),
        "the frame with the colliders is read back"
    );
    let Some(snapshot_with_the_colliders) = snapshot_with_the_colliders else {
        return;
    };

    expect_that_every_collider_reached_pixels(
        game.debug_enabled,
        game.debug_info.debug_camera,
        game.camera,
        game.current_scene.as_ref(),
        game.settings.bomb_size,
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.overlay.sprites,
        game.render_configuration.projection_size,
        &snapshot_without_the_colliders,
        &snapshot_with_the_colliders,
    );

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_every_entity_of_scene_game_reaches_screen() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    let snapshot = draw_frame_and_take_snapshot(&mut game);
    assert!(snapshot.is_some(), "the frame of the world is read back");
    let Some(snapshot) = snapshot else {
        return;
    };

    expect_that_every_entity_of_world_reached_pixels(
        game.debug_enabled,
        game.debug_info.debug_camera,
        game.camera,
        game.current_scene.as_ref(),
        game.settings.bomb_size,
        game.render_configuration.projection_size,
        &snapshot,
    );

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_every_sprite_of_scene_game_reaches_screen() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    game.camera = CAMERA_THAT_FITS_THE_LEVEL_BELOW_THE_HUD;

    let snapshot = draw_frame_and_take_snapshot(&mut game);
    assert!(snapshot.is_some(), "the frame of the world is read back");
    let Some(snapshot) = snapshot else {
        return;
    };

    if !expect_that_every_sprite_lies_inside_window(
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        &game.renderer.world.sprites,
        game.renderer.world.camera,
        &game.renderer.overlay.sprites,
        game.renderer.overlay.camera,
        &game.renderer.ui.sprites,
        game.renderer.ui.camera,
        "GAME",
    ) {
        return;
    }

    if !expect_that_every_atlas_sprite_is_recorded(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        &[
            AtlasSpriteKind::Bat0,
            AtlasSpriteKind::Bomb0,
            AtlasSpriteKind::BreakableWall0,
            AtlasSpriteKind::Door0,
            AtlasSpriteKind::Explosion0,
            AtlasSpriteKind::Life0,
            AtlasSpriteKind::Necromancer0,
            AtlasSpriteKind::Player1_0,
            AtlasSpriteKind::Skeleton0,
            AtlasSpriteKind::Slime0,
            AtlasSpriteKind::UnbreakableWall0,
        ],
        "GAME",
    ) {
        return;
    }

    expect_that_every_sprite_of_scene_reached_pixels(
        game.render_configuration.projection_size,
        &game.renderer.world.sprites,
        game.renderer.world.camera,
        &game.renderer.overlay.sprites,
        game.renderer.overlay.camera,
        &game.renderer.ui.sprites,
        game.renderer.ui.camera,
        &snapshot,
        "GAME",
    );

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_f12_shows_debug_interface_in_scene_game() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");
    if !game.debug_info.ui_started {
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

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    expect_that_f12_shows_debug_interface_in_scene(&mut game, "GAME");

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_scene_game_reaches_screen_without_debug_interface() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    if !set_up_world_with_every_entity(&mut game) {
        return;
    }

    expect_that_scene_reaches_screen_without_debug_interface(&mut game, "GAME");

    stop_game_of_render_test(&mut game);
}

/// Switches the game to a new game scene of the first level, and puts the player, one enemy of
/// every kind, a lit bomb, a solid and a destructible wall, a visible door, a pickup of every
/// kind, an explosion and a particle into its world, and sets the progress, the camera and the
/// shake of the game from it. Every Odin test of this file repeats these steps word for word.
///
/// Returns whether the world switched to the game scene.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the helper follows the steps every Odin test of this file repeats"
)]
fn set_up_world_with_every_entity(game: &mut GameInfo<'_>) -> bool {
    let game_settings = game.settings;
    let world_state = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state) = world_state else {
        return false;
    };

    world_state.level_grid.random_state =
        seed_generator_of_world(game_settings.seed, game_settings.level_at_the_start);
    world_state.level_grid.level_size = calculate_size_of_level(
        game_settings.level_at_the_start,
        game_settings.level_at_the_start,
        game_settings.seed,
    );

    const CURRENT_PLAYER_CELL: IVec2 = IVec2::new(3, 3);
    world_state.player = Player::new(
        calculate_collider_of_size_in_cell(
            CURRENT_PLAYER_CELL,
            game_settings.player_size,
            TILE_SIZE,
        ),
        IVec2::new(0, 0),
        IVec2::new(0, 0),
        CURRENT_PLAYER_CELL,
        game_settings.player_max_speed_meters_per_second,
        game_settings.lives_at_the_start,
        i32::try_from(BOMB_MAX).unwrap_or(0),
    );

    for enemy_kind in ENEMY_KINDS {
        const CURRENT_CELLS_OF_THE_ENEMY_KINDS: [IVec2; ENEMY_KIND_COUNT] = [
            IVec2::new(7, 3),
            IVec2::new(3, 5),
            IVec2::new(7, 5),
            IVec2::new(11, 5),
        ];
        let cell_of_the_enemy = *read_of_enemy_kind(&CURRENT_CELLS_OF_THE_ENEMY_KINDS, enemy_kind);

        const CURRENT_ENEMY_PATH_STEP: usize = 0;
        const CURRENT_ENEMY_STATE_TICK: i32 = 0;
        let mut enemy = Enemy::new(
            enemy_kind,
            calculate_collider_of_size_in_cell(
                cell_of_the_enemy,
                game_settings.enemy_size,
                TILE_SIZE,
            ),
            IVec2::new(0, 0),
            true,
            game_settings.animation_ticks / 2,
            EnemyStateKind::Idle,
            CURRENT_ENEMY_STATE_TICK,
            CURRENT_ENEMY_PATH_STEP,
            cell_of_the_enemy,
            game_settings.enemy_max_speed_meters_per_second,
            game_settings.enemy_hits_to_die,
            game_settings.necromancer_spawn_ticks,
        );
        if enemy_kind == EnemyKind::Skeleton {
            const CURRENT_HITS_LEFT_OF_THE_HIT_SKELETON: i32 = 1;
            enemy.hits_left = CURRENT_HITS_LEFT_OF_THE_HIT_SKELETON;
            enemy.hits_left_next = CURRENT_HITS_LEFT_OF_THE_HIT_SKELETON;
        }

        if enemy_kind == EnemyKind::Slime {
            enemy.state_kind = EnemyStateKind::Moving;

            const CURRENT_PATH_OF_THE_SLIME: [IVec2; 2] = [IVec2::new(8, 3), IVec2::new(9, 3)];
            for (cell_of_the_enemy_path, cell_of_the_path) in
                enemy.path.iter_mut().zip(CURRENT_PATH_OF_THE_SLIME)
            {
                *cell_of_the_enemy_path = cell_of_the_path;
            }
            enemy.path_length = CURRENT_PATH_OF_THE_SLIME.len();
        }

        write_at(&mut world_state.enemies, world_state.enemy_count, enemy);
        world_state.enemy_count += 1;
    }

    const CURRENT_BOMB_CELL: IVec2 = IVec2::new(11, 3);
    write_at(
        &mut world_state.bombs,
        world_state.bomb_count,
        Bomb::new(CURRENT_BOMB_CELL, game_settings.bomb_fuse_ticks, true),
    );
    world_state.bomb_count += 1;

    if let Some(wall_solid) = world_state
        .level_grid
        .walls_solid
        .get_mut(world_state.level_grid.wall_solid_count)
    {
        const CURRENT_SOLID_WALL_CELL: IVec2 = IVec2::new(11, 1);
        *wall_solid = CURRENT_SOLID_WALL_CELL;
    }
    world_state.level_grid.wall_solid_count += 1;

    const CURRENT_DESTRUCTIBLE_WALL_CELL: IVec2 = IVec2::new(3, 7);
    write_at(
        &mut world_state.level_grid.walls_destructible,
        world_state.level_grid.wall_destructible_count,
        Wall::new(CURRENT_DESTRUCTIBLE_WALL_CELL, true),
    );
    world_state.level_grid.wall_destructible_count += 1;

    const CURRENT_DOOR_CELL: IVec2 = IVec2::new(5, 7);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state.level_grid.door = Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);

    for pickup_kind in PICKUP_KINDS {
        const CURRENT_CELLS_OF_THE_PICKUPS: [IVec2; PICKUP_KIND_COUNT] =
            [IVec2::new(5, 3), IVec2::new(1, 5)];
        let cell_of_the_pickup = *read_of_pickup_kind(&CURRENT_CELLS_OF_THE_PICKUPS, pickup_kind);

        const CURRENT_PICKUP_VISIBLE: bool = true;
        write_at(
            &mut world_state.level_grid.pickups,
            world_state.level_grid.pickup_count,
            Pickup::new(pickup_kind, cell_of_the_pickup, CURRENT_PICKUP_VISIBLE),
        );
        world_state.level_grid.pickup_count += 1;
    }

    const CURRENT_TICKS_OF_THE_LEVEL_IN_THE_SHOWN_HALF_OF_THE_FLICKER: i32 = 0;
    world_state.ticks_of_the_level = CURRENT_TICKS_OF_THE_LEVEL_IN_THE_SHOWN_HALF_OF_THE_FLICKER;

    let mut cells = vec![LevelCell::default(); LEVEL_CELL_MAX];
    let count_of_the_cells = calculate_count_cells_grid(world_state.level_grid.level_size);
    calculate_blocking_and_walkable_cells_of_level(
        world_state.level_grid.level_size,
        world_state
            .level_grid
            .walls_solid
            .get(..world_state.level_grid.wall_solid_count)
            .unwrap_or(&[]),
        world_state
            .level_grid
            .walls_destructible
            .get(..world_state.level_grid.wall_destructible_count)
            .unwrap_or(&[]),
        world_state
            .bombs
            .get(..world_state.bomb_count)
            .unwrap_or(&[]),
        cells.get_mut(..count_of_the_cells).unwrap_or(&mut []),
    );

    const CURRENT_EXPLOSION_CELL: IVec2 = IVec2::new(9, 7);
    write_at(
        &mut world_state.explosions,
        world_state.explosion_count,
        Explosion::new(
            CURRENT_EXPLOSION_CELL,
            calculate_arms_of_blast(
                CURRENT_EXPLOSION_CELL,
                game_settings.blast_tiles,
                cells.get(..count_of_the_cells).unwrap_or(&[]),
                world_state.level_grid.level_size,
            ),
            game_settings.explosion_ticks,
        ),
    );
    world_state.explosion_count += 1;

    const CURRENT_PARTICLE_ANGLE: i32 = PARTICLE_ANGLE_UNIT / 8;
    const CURRENT_PARTICLE_CELL: IVec2 = IVec2::new(5, 5);
    write_at(
        &mut world_state.particles,
        world_state.particle_count,
        Particle::new(
            calculate_center_collider(calculate_collider_of_size_in_cell(
                CURRENT_PARTICLE_CELL,
                TILE_SIZE,
                TILE_SIZE,
            )),
            IVec2::new(0, 0),
            0,
            CURRENT_PARTICLE_ANGLE,
            0,
            game_settings.particle_size_max,
            game_settings.particle_ticks_max,
        ),
    );
    world_state.particle_count += 1;
    world_state.enemies_alive = i32::try_from(world_state.enemy_count).unwrap_or(0);

    let enemies_alive = world_state.enemies_alive;
    let lives = world_state.player.lives;
    let bomb_limit = world_state.player.bomb_limit;
    let level_size = world_state.level_grid.level_size;
    let collider_player = world_state.player.collider;
    determine_progress_based_on_world(game, enemies_alive, lives, bomb_limit);
    game.camera = determine_camera_based_on_player(
        level_size,
        game.camera,
        collider_player,
        game.render_configuration.projection_size,
        game.render_configuration.screen_look.game.hud_height,
    );
    game.shake = game_settings.shake_at_an_explosion;

    true
}
