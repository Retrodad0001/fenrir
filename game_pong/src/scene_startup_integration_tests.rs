use fenrir_utils::graphics::FRAME_FORMAT;
use fenrir_utils::test_helpers::{create_gpu_of_the_test, download_texture_into_a_snapshot};

use crate::core_game_info::GameInfo;
use crate::core_graphics::PreviousTick;
use crate::core_rendering::{GraphicsKind, describe_render_configuration};
use crate::test_helper::{
    TITLE_LOG_OF_THE_TESTS, expect_that_every_sprite_of_scene_reached_pixels,
    is_every_sprite_inside_window,
};
use crate::{draw, try_initialize};

#[test]
fn render_test_assert_that_every_sprite_of_scene_startup_reaches_screen() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
        .is_some()
    });
    assert!(game_initialized, "the game of the test is set up");
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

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

    assert!(
        is_every_sprite_inside_window(
            &game.renderer.world.sprites,
            &game.renderer.world.sprites_bloomed,
            &game.renderer.world.waves,
            &game.renderer.ui.glyphs,
            game.camera,
            game.render_configuration.projection_size,
        ),
        "every sprite of the startup scene lies inside the window under the camera of the game"
    );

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
