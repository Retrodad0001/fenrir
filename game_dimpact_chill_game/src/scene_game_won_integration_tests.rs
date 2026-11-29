use fenrir_utils::test_helpers::create_gpu_of_the_test;

use crate::core_debug::try_start_debug_interface;
use crate::core_game_info::GameInfo;
use crate::core_graphics::read_gpu_of_game;
use crate::core_input::{Input, WindowEvents};
use crate::core_rendering::{GraphicsKind, WINDOW_SIZE};
use crate::render_test_helpers::{
    CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST, CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
    draw_frame_and_take_snapshot, expect_that_camera_zoom_scales_scene_on_screen,
    expect_that_every_sprite_lies_inside_window, expect_that_every_sprite_of_scene_reached_pixels,
    expect_that_f12_shows_debug_interface_in_scene,
    expect_that_scene_reaches_screen_without_debug_interface, get_input_from_player_in_render_test,
    resize_window_of_render_test, stop_game_of_render_test,
};
use crate::scenes::switch_world_to_scene_of_game_won;
use crate::{set_up_game, try_initialize};

#[test]
fn render_test_assert_that_camera_zoom_scales_scene_game_won_on_screen() {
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

    switch_world_to_scene_of_game_won(&mut game.current_scene);

    expect_that_camera_zoom_scales_scene_on_screen(&mut game, "GAME_WON");

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_every_sprite_of_scene_game_won_reaches_screen() {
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

    switch_world_to_scene_of_game_won(&mut game.current_scene);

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
        "GAME_WON",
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
        "GAME_WON",
    );

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_f12_shows_debug_interface_in_scene_game_won() {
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

    switch_world_to_scene_of_game_won(&mut game.current_scene);

    expect_that_f12_shows_debug_interface_in_scene(&mut game, "GAME_WON");

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_test_assert_that_scene_game_won_reaches_screen_without_debug_interface() {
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

    switch_world_to_scene_of_game_won(&mut game.current_scene);

    expect_that_scene_reaches_screen_without_debug_interface(&mut game, "GAME_WON");

    stop_game_of_render_test(&mut game);
}
