use fenrir_utils::graphics::{FRAME_FORMAT, Gpu};
use fenrir_utils::test_helpers::{create_gpu_of_the_test, download_texture_into_a_snapshot};

use crate::core_game_info::GameInfo;
use crate::core_graphics::PreviousTick;
use crate::core_rendering::{GraphicsKind, describe_render_configuration};
use crate::test_helper::{
    TITLE_LOG_OF_THE_TESTS, expect_that_every_sprite_of_scene_reached_pixels,
    is_every_sprite_inside_window,
};
use crate::{draw, try_initialize};

/// Sets the game of a test up on the GPU of the test in the startup scene, and draws it.
#[must_use]
fn draw_startup_scene_of_test(gpu_of_the_test: Option<&Gpu>) -> GameInfo<'_> {
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
        .is_some()
    });
    assert!(game_initialized, "the game of the test is set up");

    const CURRENT_SECONDS: f32 = 0.0;
    draw(
        &mut game.renderer,
        game.camera,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );

    game
}

#[test]
fn render_given_world_is_in_startup_scene_when_it_is_drawn_then_every_sprite_lies_inside_window() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let game = draw_startup_scene_of_test(gpu_of_the_test.as_ref());

    let every_sprite_inside_window = is_every_sprite_inside_window(
        &game.renderer.world.sprites,
        &game.renderer.world.sprites_bloomed,
        &game.renderer.world.waves,
        &game.renderer.ui.glyphs,
        game.camera,
        game.render_configuration.projection_size,
    );

    const EXPECTED_EVERY_SPRITE_INSIDE_WINDOW: bool = true;
    assert_eq!(
        every_sprite_inside_window, EXPECTED_EVERY_SPRITE_INSIDE_WINDOW,
        "that every sprite of the startup scene lies inside the window under the camera of the game should be {EXPECTED_EVERY_SPRITE_INSIDE_WINDOW}, it is {every_sprite_inside_window}"
    );
}

#[test]
fn render_given_world_is_in_startup_scene_when_it_is_drawn_then_every_sprite_reaches_pixels_of_frame()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let game = draw_startup_scene_of_test(gpu_of_the_test.as_ref());
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    let snapshot_frame = game
        .renderer
        .world
        .target
        .as_ref()
        .and_then(|world_target| {
            download_texture_into_a_snapshot(
                FRAME_FORMAT,
                gpu,
                world_target,
                game.renderer.frame_size,
            )
        });
    assert!(snapshot_frame.is_some(), "the frame texture is read back");
    let snapshot_frame = snapshot_frame.unwrap_or_default();

    expect_that_every_sprite_of_scene_reached_pixels(
        &game.renderer.world.sprites,
        &game.renderer.world.sprites_bloomed,
        &game.renderer.world.waves,
        &game.renderer.ui.glyphs,
        game.camera,
        game.render_configuration.projection_size,
        "startup",
        &snapshot_frame,
    );
}
