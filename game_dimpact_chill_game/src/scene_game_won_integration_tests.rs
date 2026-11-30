use fenrir_utils::test_helpers::create_gpu_of_the_test;

use crate::core_debug::try_start_debug_interface;
use crate::core_game_info::GameInfo;
use crate::core_graphics::read_gpu_of_game;
use crate::core_input::{Input, WindowEvents};
use crate::core_rendering::{GraphicsKind, WINDOW_SIZE};
use crate::render_test_helpers::{
    CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST, CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
    FrameOfScene, draw_frame_of_scene, expect_that_camera_zoom_scales_scene_on_screen,
    expect_that_debug_interface_reaches_pixels_after_f12,
    expect_that_every_sprite_lies_inside_window, expect_that_every_sprite_of_scene_reached_pixels,
    expect_that_scene_reaches_screen_without_debug_interface, get_input_from_player_in_render_test,
    resize_window_of_render_test, start_game_of_render_test, stop_game_of_render_test,
};
use crate::scenes::switch_world_to_scene_of_game_won;
use crate::{set_up_game, try_initialize};

#[test]
fn render_given_debug_view_of_game_won_scene_when_debug_camera_zooms_in_then_sprite_reaches_pixels_under_zoomed_camera()
 {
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

/// Starts a render test in the game won scene and draws a frame of it.
///
/// Returns the frame, or `None` when the frame is missing.
#[must_use]
fn draw_frame_of_game_won_scene() -> Option<FrameOfScene> {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    const CURRENT_DEBUG_INTERFACE_WANTED: bool = false;
    if !start_game_of_render_test(
        &mut game,
        gpu_of_the_test.as_ref(),
        CURRENT_DEBUG_INTERFACE_WANTED,
    ) {
        return None;
    }

    switch_world_to_scene_of_game_won(&mut game.current_scene);

    let frame = draw_frame_of_scene(&mut game);

    stop_game_of_render_test(&mut game);

    frame
}

#[test]
fn render_given_game_won_scene_when_frame_is_drawn_then_every_sprite_lies_inside_window() {
    let Some(frame) = draw_frame_of_game_won_scene() else {
        return;
    };

    let _every_sprite_lies_inside_the_window = expect_that_every_sprite_lies_inside_window(
        frame.hud_height,
        frame.projection_size,
        &frame.world_sprites,
        frame.world_camera,
        &frame.overlay_sprites,
        frame.overlay_camera,
        &frame.ui_sprites,
        frame.ui_camera,
        "GAME_WON",
    );
}

#[test]
fn render_given_game_won_scene_when_frame_is_drawn_then_every_sprite_reaches_pixels() {
    let Some(frame) = draw_frame_of_game_won_scene() else {
        return;
    };

    expect_that_every_sprite_of_scene_reached_pixels(
        frame.projection_size,
        &frame.world_sprites,
        frame.world_camera,
        &frame.overlay_sprites,
        frame.overlay_camera,
        &frame.ui_sprites,
        frame.ui_camera,
        &frame.snapshot,
        "GAME_WON",
    );
}

#[test]
fn render_given_game_won_scene_without_debug_interface_when_f12_is_pressed_then_debug_interface_reaches_pixels()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    const CURRENT_DEBUG_INTERFACE_WANTED: bool = true;
    if !start_game_of_render_test(
        &mut game,
        gpu_of_the_test.as_ref(),
        CURRENT_DEBUG_INTERFACE_WANTED,
    ) {
        return;
    }

    switch_world_to_scene_of_game_won(&mut game.current_scene);

    expect_that_debug_interface_reaches_pixels_after_f12(&mut game, "GAME_WON");

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_given_game_won_scene_without_debug_interface_when_frame_is_drawn_then_every_sprite_reaches_pixels()
 {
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
