use fenrir_utils::graphics::SpriteInstance;
use fenrir_utils::math::{METER, calculate_distance_per_tick};
use fenrir_utils::test_helpers::create_gpu_of_the_test;
use fenrir_utils::types::FRect;

use crate::core_debug::try_start_debug_interface;
use crate::core_entities::read_of_enemy_kind;
use crate::core_game_info::GameInfo;
use crate::core_graphics::{read_gpu_of_game, read_layer_size_of_atlases};
use crate::core_input::{Input, WindowEvents};
use crate::core_rendering::{
    DIMPACT_LOGO_ID, ENEMY_ATLAS_SPRITES, GraphicsKind, PLAYER_ATLAS_SPRITE, WINDOW_SIZE,
    calculate_atlas_index_of_logo,
};
use crate::core_scenes::SceneKind;
use crate::render_test_helpers::{
    CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST, CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
    draw_frame_and_take_snapshot, expect_that_camera_zoom_scales_scene_on_screen,
    expect_that_every_atlas_sprite_is_recorded, expect_that_every_sprite_lies_inside_window,
    expect_that_every_sprite_of_scene_reached_pixels,
    expect_that_f12_shows_debug_interface_in_scene,
    expect_that_scene_reaches_screen_without_debug_interface, get_input_from_player_in_render_test,
    is_instance_of_sprite_atlas, is_place_different_between_snapshots,
    resize_window_of_render_test, stop_game_of_render_test,
};
use crate::scene_startup::{
    LOGO_BOUNCE_PERIOD_TICKS, PARADE_SPEED_METERS_PER_SECOND, PARADE_WALKER_COUNT,
    PARADE_WALKER_KINDS, ParadeWalkerKind,
};
use crate::{set_up_game, try_initialize};

#[test]
fn render_test_assert_that_camera_zoom_scales_scene_startup_on_screen() {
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

    assert!(
        matches!(game.current_scene, Some(SceneKind::Startup(_))),
        "the game of the render test starts in the startup scene"
    );
    if let Some(SceneKind::Startup(scene_state)) = game.current_scene.as_mut() {
        const CURRENT_RIGHT_OF_THE_PARADE: i32 = 21 * METER / 10;
        scene_state.world_state.parade_tick = CURRENT_RIGHT_OF_THE_PARADE
            / calculate_distance_per_tick(PARADE_SPEED_METERS_PER_SECOND);
    }

    expect_that_camera_zoom_scales_scene_on_screen(&mut game, "STARTUP");

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_every_sprite_of_scene_startup_reaches_screen() {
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

    assert!(
        matches!(game.current_scene, Some(SceneKind::Startup(_))),
        "the game of the render test starts in the startup scene"
    );
    if let Some(SceneKind::Startup(scene_state)) = game.current_scene.as_mut() {
        const CURRENT_RIGHT_OF_THE_PARADE: i32 = 21 * METER / 10;
        scene_state.world_state.parade_tick = CURRENT_RIGHT_OF_THE_PARADE
            / calculate_distance_per_tick(PARADE_SPEED_METERS_PER_SECOND);
    }

    let snapshot = draw_frame_and_take_snapshot(&mut game);
    assert!(snapshot.is_some(), "the frame of the scene is read back");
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
        "STARTUP",
    ) {
        return;
    }

    let atlas_sprites_of_the_parade = PARADE_WALKER_KINDS.map(|walker_kind| match walker_kind {
        ParadeWalkerKind::Player => PLAYER_ATLAS_SPRITE,
        ParadeWalkerKind::Enemy(enemy_kind) => {
            *read_of_enemy_kind(&ENEMY_ATLAS_SPRITES, enemy_kind)
        }
    });
    if !expect_that_every_atlas_sprite_is_recorded(
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
        &game.renderer.world.sprites,
        &game.renderer.overlay.sprites,
        &game.renderer.ui.sprites,
        &atlas_sprites_of_the_parade,
        "STARTUP",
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
        "STARTUP",
    );

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_f12_shows_debug_interface_in_scene_startup() {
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

    assert!(
        matches!(game.current_scene, Some(SceneKind::Startup(_))),
        "the game of the render test starts in the startup scene"
    );
    if let Some(SceneKind::Startup(scene_state)) = game.current_scene.as_mut() {
        const CURRENT_RIGHT_OF_THE_PARADE: i32 = 21 * METER / 10;
        scene_state.world_state.parade_tick = CURRENT_RIGHT_OF_THE_PARADE
            / calculate_distance_per_tick(PARADE_SPEED_METERS_PER_SECOND);
    }

    expect_that_f12_shows_debug_interface_in_scene(&mut game, "STARTUP");

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_logo_of_scene_startup_moves_on_screen_over_half_a_bounce() {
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

    assert!(
        matches!(game.current_scene, Some(SceneKind::Startup(_))),
        "the game of the render test starts in the startup scene"
    );

    const CURRENT_PARADE_TICK_WITH_THE_LOGO_AT_REST: i32 = 0;
    if let Some(SceneKind::Startup(scene_state)) = game.current_scene.as_mut() {
        scene_state.world_state.parade_tick = CURRENT_PARADE_TICK_WITH_THE_LOGO_AT_REST;
    }

    let snapshot_at_rest = draw_frame_and_take_snapshot(&mut game);
    assert!(
        snapshot_at_rest.is_some(),
        "the frame with the logo at rest is read back"
    );
    let Some(snapshot_at_rest) = snapshot_at_rest else {
        return;
    };

    let instances_of_the_logo: Vec<SpriteInstance> = game
        .renderer
        .ui
        .sprites
        .iter()
        .filter(|instance| instance.atlas_index == calculate_atlas_index_of_logo(DIMPACT_LOGO_ID))
        .copied()
        .collect();

    const EXPECTED_INSTANCES_OF_THE_LOGO: usize = 1;
    assert_eq!(
        instances_of_the_logo.len(),
        EXPECTED_INSTANCES_OF_THE_LOGO,
        "the startup scene should record {EXPECTED_INSTANCES_OF_THE_LOGO} instance of the logo, it recorded {}",
        instances_of_the_logo.len()
    );

    let instance_of_the_logo_at_rest = instances_of_the_logo.first().copied().unwrap_or_default();

    const CURRENT_PARADE_TICK_AFTER_HALF_A_BOUNCE_PERIOD: i32 = LOGO_BOUNCE_PERIOD_TICKS / 2;
    if let Some(SceneKind::Startup(scene_state)) = game.current_scene.as_mut() {
        scene_state.world_state.parade_tick = CURRENT_PARADE_TICK_AFTER_HALF_A_BOUNCE_PERIOD;
    }
    let snapshot_after_half_a_bounce = draw_frame_and_take_snapshot(&mut game);
    assert!(
        snapshot_after_half_a_bounce.is_some(),
        "the frame after half a bounce period is read back"
    );
    let Some(snapshot_after_half_a_bounce) = snapshot_after_half_a_bounce else {
        return;
    };

    let place_of_the_logo_at_rest_differs = is_place_different_between_snapshots(
        &snapshot_at_rest,
        &snapshot_after_half_a_bounce,
        FRect::new(
            instance_of_the_logo_at_rest.pos.x,
            instance_of_the_logo_at_rest.pos.y,
            instance_of_the_logo_at_rest.size.x,
            instance_of_the_logo_at_rest.size.y,
        ),
        game.render_configuration.projection_size,
        game.renderer.ui.camera,
    );
    assert!(
        place_of_the_logo_at_rest_differs,
        "the place of the logo at rest should differ between the frame at parade tick {CURRENT_PARADE_TICK_WITH_THE_LOGO_AT_REST} and the frame after half a bounce period, at parade tick {CURRENT_PARADE_TICK_AFTER_HALF_A_BOUNCE_PERIOD}"
    );

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_scene_startup_reaches_screen_without_debug_interface() {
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

    assert!(
        matches!(game.current_scene, Some(SceneKind::Startup(_))),
        "the game of the render test starts in the startup scene"
    );
    if let Some(SceneKind::Startup(scene_state)) = game.current_scene.as_mut() {
        const CURRENT_RIGHT_OF_THE_PARADE: i32 = 21 * METER / 10;
        scene_state.world_state.parade_tick = CURRENT_RIGHT_OF_THE_PARADE
            / calculate_distance_per_tick(PARADE_SPEED_METERS_PER_SECOND);
    }

    let snapshot_of_the_parade = draw_frame_and_take_snapshot(&mut game);
    assert!(
        snapshot_of_the_parade.is_some(),
        "the frame that records the parade is read back"
    );

    let walkers_recorded = game
        .renderer
        .ui
        .sprites
        .iter()
        .filter(|instance| is_instance_of_sprite_atlas(instance.atlas_index))
        .count();

    const EXPECTED_WALKERS_RECORDED: usize = PARADE_WALKER_COUNT;
    assert_eq!(
        walkers_recorded, EXPECTED_WALKERS_RECORDED,
        "the startup scene should record {EXPECTED_WALKERS_RECORDED} walkers of the parade inside the view, it recorded {walkers_recorded}"
    );

    expect_that_scene_reaches_screen_without_debug_interface(&mut game, "STARTUP");

    stop_game_of_render_test(&mut game);
}
