use fenrir_utils::test_helpers::create_gpu_of_the_test;
use glam::IVec2;

use crate::core_game_info::GameInfo;
use crate::core_graphics::read_gpu_of_game;
use crate::core_input::InputCommand;
use crate::core_logging::stop_logging;
use crate::core_rendering::{GraphicsKind, describe_render_configuration};
use crate::test_helper::{build_input_with_commands, start_logging_of_test};
use crate::{try_set_up_demo, update_controls_frame};

#[test]
fn render_given_demo_is_set_up_on_gpu_when_window_is_resized_to_640_by_360_then_frame_size_is_640_by_360()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let frame_input = build_input_with_commands(&[InputCommand::WindowResized]);

    const CURRENT_WINDOW_PIXEL_SIZE: IVec2 = IVec2::new(640, 360);
    game.window_pixel_size = CURRENT_WINDOW_PIXEL_SIZE;
    update_controls_frame(
        &mut game.renderer.world.target,
        &mut game.renderer.light.target,
        &mut game.renderer.output_texture,
        &mut game.renderer.frame_size,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.renderer.light.light_format,
        game.window_pixel_size,
        &frame_input,
    );

    const EXPECTED_FRAME_SIZE: IVec2 = CURRENT_WINDOW_PIXEL_SIZE;
    assert_eq!(
        game.renderer.frame_size, EXPECTED_FRAME_SIZE,
        "the size of the render targets after the window is resized to {CURRENT_WINDOW_PIXEL_SIZE} pixels should be {EXPECTED_FRAME_SIZE}, it is {}",
        game.renderer.frame_size
    );

    stop_logging();
}
