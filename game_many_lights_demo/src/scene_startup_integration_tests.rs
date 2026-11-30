use fenrir_utils::test_helpers::create_gpu_of_the_test;

use crate::core_game_info::GameInfo;
use crate::core_logging::stop_logging;
use crate::core_rendering::{GraphicsKind, describe_render_configuration};
use crate::core_scenes::SceneKind;
use crate::test_helper::{
    DrawnFrameOfTest, InstanceListOfTest, calculate_place_on_screen,
    draw_and_read_window_into_a_drawn_frame, draw_and_read_window_into_a_snapshot,
    expect_that_every_list_of_scene_recorded_instances,
    expect_that_every_sprite_lies_inside_window, expect_that_every_sprite_of_scene_reached_pixels,
    is_place_changed_between_snapshots, list_instance_lists_of_overlay, start_logging_of_test,
};
use crate::{draw, try_set_up_demo};

#[test]
fn render_given_startup_scene_when_frame_is_drawn_then_overlay_glyphs_list_records_instances() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    draw(&mut game, 1.0);

    expect_that_every_list_of_scene_recorded_instances(
        "STARTUP",
        &[InstanceListOfTest {
            name: "overlay glyphs",
            instances: &game.renderer.overlay.glyphs,
        }],
    );

    stop_logging();
}

/// Sets the demo of the test up on the GPU and draws frames of the startup scene.
#[must_use]
fn draw_startup_scene_of_test() -> Option<DrawnFrameOfTest> {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let result = draw_and_read_window_into_a_drawn_frame(&mut game, "of the startup scene");

    stop_logging();

    result
}

#[test]
fn render_given_startup_scene_when_frames_are_drawn_then_every_overlay_sprite_lies_inside_window() {
    let Some(drawn_frame) = draw_startup_scene_of_test() else {
        return;
    };

    let _every_sprite_inside = expect_that_every_sprite_lies_inside_window(
        drawn_frame.projection_size,
        &list_instance_lists_of_overlay(&drawn_frame.overlay_sprites, &drawn_frame.overlay_glyphs),
        drawn_frame.camera,
        "STARTUP",
    );
}

#[test]
fn render_given_startup_scene_when_frames_are_drawn_then_every_recorded_sprite_reaches_screen() {
    let Some(drawn_frame) = draw_startup_scene_of_test() else {
        return;
    };

    expect_that_every_sprite_of_scene_reached_pixels(
        drawn_frame.projection_size,
        &[
            &drawn_frame.light_glows,
            &drawn_frame.light_torches,
            &drawn_frame.overlay_sprites,
            &drawn_frame.overlay_glyphs,
        ],
        drawn_frame.camera,
        "STARTUP",
        &drawn_frame.snapshot,
    );
}

#[test]
fn render_given_start_item_is_not_hovered_when_start_item_is_drawn_hovered_then_start_item_on_screen_changes()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    const CURRENT_START_HOVERED: bool = true;
    let in_the_startup =
        set_start_hovered_of_scene_startup(&mut game.current_scene, CURRENT_START_HOVERED);
    assert!(
        in_the_startup,
        "the world of the test is in the startup scene"
    );

    const CURRENT_FRAMES_OF_A_LOOK: usize = 1;
    let Some(snapshot_hovered) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_A_LOOK,
        "with the start item hovered",
    ) else {
        return;
    };

    const CURRENT_START_HOVERED_AWAY: bool = false;
    let _in_the_startup =
        set_start_hovered_of_scene_startup(&mut game.current_scene, CURRENT_START_HOVERED_AWAY);
    let Some(snapshot_away) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_A_LOOK,
        "with the start item not hovered",
    ) else {
        return;
    };

    let place_of_the_start_item =
        calculate_place_on_screen(game.render_configuration.frect_start_item, game.camera);
    let the_hover_reached_the_pixels = is_place_changed_between_snapshots(
        &snapshot_hovered,
        &snapshot_away.pixels,
        place_of_the_start_item,
        game.render_configuration.projection_size,
    );

    const EXPECTED_THE_HOVER_REACHED_THE_PIXELS: bool = true;
    assert_eq!(
        the_hover_reached_the_pixels, EXPECTED_THE_HOVER_REACHED_THE_PIXELS,
        "that the start item at {place_of_the_start_item:?} drawn hovered differs from the start item drawn not hovered should be {EXPECTED_THE_HOVER_REACHED_THE_PIXELS}, it is {the_hover_reached_the_pixels}"
    );

    stop_logging();
}

#[must_use]
fn set_start_hovered_of_scene_startup(
    scene_kind: &mut Option<SceneKind>,
    start_hovered: bool,
) -> bool {
    match scene_kind {
        Some(SceneKind::Startup(scene_state)) => {
            scene_state.start_hovered = start_hovered;
            true
        }
        Some(SceneKind::Game(_)) | None => false,
    }
}
